#!/usr/bin/env python3
"""Pack Brasil: Séries A+B (transfermarkt) + Copa do Brasil + estaduais
(Carioca/Paulista/Mineiro/Gaúcho) com dados reais de cidade/estádio do
openfootball/clubs. Reconstruído em 24/07 após perda do arquivo original
(queda momentânea do drive D:) — mesma lógica, mais valor de mercado real
por jogador e peso do clube no overall (paridade com build_world_pack.py).

Uso:  python build_brazil_pack.py
Saída: data-pipeline/out/brasil-2026/
"""

import csv
import json
import math
import re
import unicodedata
from datetime import date, timedelta
from pathlib import Path

HERE = Path(__file__).parent
TM = HERE.parent.parent / "data-sources" / "football-datasets" / "datalake" / "transfermarkt"
OF_BR = HERE.parent.parent / "data-sources" / "south-america" / "brazil"
OF_CLUBS = HERE.parent.parent / "data-sources" / "clubs" / "south-america" / "brazil"
OUT = HERE / "out" / "brasil-2026"

# ── 1. Clubes das Séries A/B (openfootball = fonte de verdade) ──────────────

def parse_of_clubs(path: Path) -> list[str]:
    """Extrai nomes de clube únicos de um arquivo .txt do openfootball."""
    clubs: set[str] = set()
    pat = re.compile(r"^\s*(?:\d{1,2}[.:]\d{2}\s+)?(.+?)\s+v\s+(.+?)(?:\s+\d+-\d+.*)?$")
    for line in path.read_text(encoding="utf-8").splitlines():
        m = pat.match(line)
        if m and " v " in line:
            for name in (m.group(1), m.group(2)):
                name = re.sub(r"\[.*?\]", "", name)
                name = re.sub(r"\s+\d+-\d+.*$", "", name).strip()
                if name and not name.startswith(("#", "=", "▪")):
                    clubs.add(name)
    seen: dict[str, str] = {}
    for c in sorted(clubs):
        seen.setdefault(norm(c), c)
    return sorted(seen.values())


def norm(s: str) -> str:
    s = unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower()
    s = re.sub(r"\(\d+\)", "", s)
    stop = {"fc", "cr", "ca", "sc", "se", "ec", "cd", "af", "fbc", "fbpa", "esporte",
            "clube", "club", "de", "do", "da", "atletico", "futebol", "regatas", "b"}
    return " ".join(w for w in re.split(r"\W+", s) if w and w not in stop)


ALIASES = {
    "rb bragantino": "red bull bragantino",
    "cr vasco gama": "vasco gama",
    "paranaense": "athletico paranaense",
    "remo": "remo pa",
}


def build_club_match(of_names: list[str], tm_clubs: dict[str, dict]) -> dict[str, str]:
    """openfootball name -> tm club_id, injetivo: cada clube TM usado uma vez só."""
    tm_by_norm = {norm(c["club_name"]): cid for cid, c in tm_clubs.items()}
    result: dict[str, str] = {}
    used: set[str] = set()
    pending = []
    for of in of_names:
        n = ALIASES.get(norm(of), norm(of))
        cid = tm_by_norm.get(n)
        if cid and cid not in used:
            result[of] = cid
            used.add(cid)
        else:
            pending.append(of)
    scored = []
    for of in pending:
        of_tok = set(ALIASES.get(norm(of), norm(of)).split())
        for tmn, cid in tm_by_norm.items():
            score = len(of_tok & set(tmn.split())) / max(1, len(of_tok))
            if score >= 0.5:
                scored.append((score, of, cid))
    misses = set(pending)
    for score, of, cid in sorted(scored, reverse=True):
        if of in misses and cid not in used:
            result[of] = cid
            used.add(cid)
            misses.discard(of)
    if misses:
        print(f"[!] sem match TM ({len(misses)}): {sorted(misses)}")
    return result


# ── 1b. Cidades e estádios reais (openfootball/clubs) ───────────────────────

def parse_br_clubs() -> dict[str, str]:
    """nome normalizado (canônico ou apelido) -> cidade."""
    cities: dict[str, str] = {}
    for raw in (OF_CLUBS / "br.clubs.txt").read_text(encoding="utf-8").splitlines():
        line = raw.split("#")[0].rstrip()
        if not line or line.startswith(("=", "|", " ")):
            if line.strip().startswith("|") and cities.get("_last"):
                for alias in line.strip().lstrip("|").split("|"):
                    if alias.strip():
                        cities[norm(alias)] = cities["_last"]
            continue
        if "," in line:
            parts = [p.strip() for p in line.split(",")]
            name, city = parts[0], parts[-1]
            if city and not city.isdigit():
                cities[norm(name)] = city
                cities["_last"] = city
    cities.pop("_last", None)
    return cities


def parse_br_stadiums() -> dict[str, tuple[str, int | None]]:
    """nome normalizado do clube -> (nome do estádio limpo de $patrocínio$, capacidade)."""
    stadiums: dict[str, tuple[str, int | None]] = {}
    last: tuple[str, int | None] | None = None
    for raw in (OF_CLUBS / "br.stadiums.txt").read_text(encoding="utf-8").splitlines():
        line = raw.rstrip()
        m = re.match(r"^#\s*club:\s*(.+)$", line.strip())
        if m and last:
            for club in m.group(1).split(","):
                stadiums[norm(club)] = last
            continue
        if line and not line.startswith(("#", "=", "|", " ")) and "," in line:
            parts = [p.strip() for p in line.split(",")]
            name = parts[0].replace("$", "")
            cap = None
            if len(parts) > 1:
                digits = parts[1].replace("_", "").replace(".", "")
                if digits.isdigit():
                    cap = int(digits)
            if name:
                last = (name, cap)
    return stadiums


def download_logos(clubs: list[tuple[str, str]], out_dir: Path) -> dict[str, str]:
    """[(slug, logo_url)] -> {slug: caminho relativo}; baixa via curl, segue se falhar."""
    import subprocess
    out_dir.mkdir(parents=True, exist_ok=True)
    paths: dict[str, str] = {}
    for slug, url in clubs:
        if not url:
            continue
        dest = out_dir / f"{slug}.png"
        if not dest.exists():
            r = subprocess.run(["curl", "-sL", "--max-time", "20", "-o", str(dest), url])
            if r.returncode != 0 or not dest.exists() or dest.stat().st_size < 500:
                dest.unlink(missing_ok=True)
                print(f"[!] escudo falhou: {slug}")
                continue
        paths[slug] = f"assets/logos/{slug}.png"
    return paths


ESTADIOS_EXTRA = {
    "fluminense": "Estádio Jornalista Mário Filho",
    "bahia": "Arena Fonte Nova", "vitoria": "Estádio Manoel Barradas",
    "coritiba": "Estádio Major Antônio Couto Pereira",
    "chapecoense": "Arena Condá", "bragantino": "Estádio Nabi Abi Chedid",
    "mirassol": "Estádio José Maria de Campos Maia", "remo": "Estádio Evandro Almeida",
    "avai": "Estádio Aderbal Ramos da Silva", "amazonas": "Arena da Amazônia",
    "goianiense": "Estádio Antônio Accioly", "goias": "Estádio Hailé Pinheiro",
    "novorizontino": "Estádio Doutor Jorge Ismael de Biasi",
    "brasil-de-pelotas": "Estádio Bento Freitas", "gremio-esportivo-brasil": "Estádio Bento Freitas",
    "operario": "Estádio Germano Krüger", "vila-nova": "Estádio Onésio Brasileiro Alvarenga",
    "regatas-brasil": "Estádio Rei Pelé", "guaratingueta": "Estádio Dario Rodrigues Leite",
    "botafogo-sp": "Estádio Santa Cruz",
    "novo-hamburgo": "Estádio do Vale", "paysandu": "Estádio Leônidas Sodré de Castro",
    "america-mineiro": "Arena Independência", "america-fc": "Arena Independência",
    "athletic": "Arena Sicredi", "ferroviaria": "Estádio Fonte Luminosa",
    "cuiaba": "Arena Pantanal", "criciuma": "Estádio Heriberto Hülse",
    "volta-redonda": "Estádio Raulino de Oliveira", "sport": "Ilha do Retiro",
    "nautico": "Estádio dos Aflitos", "ceara": "Arena Castelão", "fortaleza": "Arena Castelão",
    "juventude": "Estádio Alfredo Jaconi", "ponte-preta": "Estádio Moisés Lucarelli",
    "guarani": "Estádio Brinco de Ouro", "ituano": "Estádio Novelli Júnior",
    "santa-cruz": "Estádio do Arruda", "sampaio": "Estádio Castelão (MA)",
    "parana": "Estádio Durival Britto", "londrina": "Estádio do Café",
    "tombense": "Estádio Antônio Guimarães de Almeida", "vasco": "Estádio Vasco da Gama",
}


# ── 2. Derivação (overall, potencial, salário/valor sintéticos do motor) ────

def derive_overall(value: float, age: int, values_sorted: list[float], club_avg_value: float = 0.0) -> int:
    """Escala logarítmica sobre o valor de mercado absoluto (não percentil de
    ranking — com centenas de jogadores no pack, percentil colava craque e
    titular mediano na mesma nota). Sem valor individual, usa o peso do
    clube (valor médio do elenco) como sinal em vez de um piso fixo — um
    reserva do Flamengo sem avaliação ainda é melhor que o titular de um
    clube pequeno sem avaliação. Calibrado pro teto do Brasileirão
    (~38M -> ~93) até o piso de elenco (~0.15M -> ~48)."""
    if value <= 0:
        base = 46.0 + (8.0 * math.log10(club_avg_value / 1_000_000 + 0.2) if club_avg_value > 0 else 0.0)
        base = max(42.0, min(62.0, base))
    else:
        base = 62.1 + 19.54 * math.log10(value / 1_000_000 + 0.15)
    if age <= 21:
        base += 1  # margem de crescimento aparece como leve boost
    elif age >= 33:
        base -= 2
    return max(45, min(99, round(base)))


def load_value_trajectories(tm_dir: Path) -> dict[str, float]:
    """player_id -> razão (valor atual / valor de ~2 anos atrás)."""
    from collections import defaultdict
    history: dict[str, list[tuple[str, float]]] = defaultdict(list)
    path = tm_dir / "player_market_value" / "player_market_value.csv"
    if not path.exists():
        return {}
    with open(path, encoding="utf-8", errors="ignore") as f:
        for r in csv.DictReader(f):
            try:
                history[r["player_id"]].append((r["date_unix"], float(r["value"])))
            except ValueError:
                pass
    trajectories: dict[str, float] = {}
    for pid, points in history.items():
        points.sort()
        latest_date_s, latest_val = points[-1]
        if latest_val <= 0:
            continue
        try:
            latest_date = date.fromisoformat(latest_date_s)
        except ValueError:
            continue
        target = latest_date - timedelta(days=700)
        past_val = None
        for date_s, val in points:
            try:
                d = date.fromisoformat(date_s)
            except ValueError:
                continue
            if d <= target:
                past_val = val
            else:
                break
        if past_val and past_val > 0:
            trajectories[pid] = latest_val / past_val
    return trajectories


def derive_potential(overall: int, age: int, trajectory: float | None) -> int:
    """Curva do jogador modulada pela trajetória real de valor de mercado."""
    if age <= 18:
        baseline = 22
    elif age <= 20:
        baseline = 15
    elif age <= 22:
        baseline = 9
    elif age <= 25:
        baseline = 3
    else:
        baseline = 0
    if trajectory is None:
        mult = 1.0
    elif trajectory >= 1.5:
        mult = 1.4
    elif trajectory >= 1.15:
        mult = 1.15
    elif trajectory <= 0.6:
        mult = 0.25
    elif trajectory <= 0.85:
        mult = 0.6
    else:
        mult = 1.0
    return max(overall, min(99, overall + round(baseline * mult)))


def engine_market_value(overall: int, age: int) -> float:
    """Replica exata da fórmula do motor (generation.rs) — usada só pros
    jogadores genéricos, que não têm valor real."""
    age_factor = 1.5 if age <= 23 else 1.2 if age <= 28 else 0.8 if age <= 32 else 0.4
    return (overall ** 2) * 500.0 * age_factor


def engine_annual_wage(overall: int, age: int) -> float:
    return max(engine_market_value(overall, age) / 200.0, 500.0)


POS_MAP = [  # main_position transfermarkt -> Position do domínio OFM (nomes de variante)
    ("Goalkeeper", "Goalkeeper"), ("Centre-Back", "CenterBack"), ("Left-Back", "LeftBack"),
    ("Right-Back", "RightBack"), ("Defensive Midfield", "DefensiveMidfielder"),
    ("Central Midfield", "CentralMidfielder"), ("Attacking Midfield", "AttackingMidfielder"),
    ("Left Midfield", "LeftMidfielder"), ("Right Midfield", "RightMidfielder"),
    ("Left Winger", "LeftWinger"), ("Right Winger", "RightWinger"),
    ("Centre-Forward", "Striker"), ("Second Striker", "Striker"), ("Sweeper", "CenterBack"),
    ("Midfield", "CentralMidfielder"), ("Defender", "CenterBack"), ("Attack", "Striker"),
]


def map_position(tm_pos: str) -> str:
    for key, ofm in POS_MAP:
        if key in tm_pos:
            return ofm
    return "CentralMidfielder"


def slugify(s: str) -> str:
    s = unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower()
    return re.sub(r"-+", "-", re.sub(r"[^a-z0-9]", "-", s)).strip("-")


CORES = {
    "flamengo": ("#C52613", "#000000"), "corinthians": ("#000000", "#FFFFFF"),
    "palmeiras": ("#006437", "#FFFFFF"), "sao-paulo": ("#FE0000", "#000000"),
    "santos": ("#000000", "#FFFFFF"), "gremio": ("#0D80BF", "#000000"),
    "internacional": ("#E5050F", "#FFFFFF"), "cruzeiro": ("#003399", "#FFFFFF"),
    "mineiro": ("#000000", "#FFFFFF"), "botafogo": ("#000000", "#FFFFFF"),
    "vasco": ("#000000", "#FFFFFF"), "fluminense": ("#870A28", "#00613C"),
    "bahia": ("#0055A4", "#E30613"), "vitoria": ("#E30613", "#000000"),
    "bragantino": ("#FFFFFF", "#E30613"), "paranaense": ("#E30613", "#000000"),
    "coritiba": ("#00A550", "#FFFFFF"), "chapecoense": ("#00A550", "#FFFFFF"),
    "remo": ("#0055A4", "#FFFFFF"), "mirassol": ("#FFD700", "#00A550"),
}


def club_colors(slug: str) -> tuple[str, str]:
    for key, cores in CORES.items():
        if key in slug:
            return cores
    return ("#1F6FB2", "#FFFFFF")


SQUAD_TARGET = 20
GENERIC_OVERALL_LO = 38
GENERIC_OVERALL_HI = 50
GENERIC_POSITIONS = (
    ["Goalkeeper"] * 2
    + ["CenterBack", "LeftBack", "RightBack"] * 2
    + ["DefensiveMidfielder", "CentralMidfielder", "AttackingMidfielder"] * 2
    + ["LeftWinger", "RightWinger", "Striker"] * 2
)


# ── 3. Main ─────────────────────────────────────────────────────────────────

def main() -> None:
    from build_world_pack import CONF_EXTRA, PAISES_LIGA, country_id

    serie_a = parse_of_clubs(OF_BR / "2026_br1.txt")
    serie_b = parse_of_clubs(OF_BR / "2025_br2.txt")
    resolve = lambda c: ALIASES.get(norm(c), norm(c))
    norms_a = {resolve(c) for c in serie_a}
    serie_b = [c for c in serie_b if resolve(c) not in norms_a]
    # rebaixados da Série A 2025 completam a B 2026
    serie_a_2025 = parse_of_clubs(OF_BR / "2025_br1.txt")
    norms_b = {resolve(c) for c in serie_b}
    for c in serie_a_2025:
        if resolve(c) not in norms_a and resolve(c) not in norms_b:
            serie_b.append(c)
            norms_b.add(resolve(c))
    print(f"Série A: {len(serie_a)} clubes · Série B: {len(serie_b)} clubes")

    tm_clubs: dict[str, dict] = {}
    with open(TM / "team_details" / "team_details.csv", encoding="utf-8", errors="ignore") as f:
        for r in csv.DictReader(f):
            if r["country_name"] == "Brazil":
                cur = tm_clubs.get(r["club_id"])
                if not cur or r["season_id"] > cur["season_id"]:
                    tm_clubs[r["club_id"]] = r

    match = build_club_match(serie_a + serie_b, tm_clubs)

    values: dict[str, float] = {}
    with open(TM / "player_latest_market_value" / "player_latest_market_value.csv",
              encoding="utf-8", errors="ignore") as f:
        for r in csv.DictReader(f):
            try:
                values[r["player_id"]] = float(r["value"])
            except ValueError:
                pass

    wanted_ids = set(match.values())
    players_by_club: dict[str, list[dict]] = {cid: [] for cid in wanted_ids}
    with open(TM / "player_profiles" / "player_profiles.csv", encoding="utf-8", errors="ignore") as f:
        for r in csv.DictReader(f):
            if r["current_club_id"] in wanted_ids and not r.get("date_of_death"):
                players_by_club[r["current_club_id"]].append(r)

    all_values = sorted(v for cid in wanted_ids for p in players_by_club[cid]
                        if (v := values.get(p["player_id"], 0.0)) > 0)
    trajectories = load_value_trajectories(TM)
    print(f"[ok] trajetórias de valor carregadas: {len(trajectories)}")

    # ── Emissão do package ──────────────────────────────────────────────────
    for sub in ("confederations", "countries", "teams", "players", "competitions"):
        (OUT / sub).mkdir(parents=True, exist_ok=True)

    (OUT / "package.json").write_text(json.dumps({
        "schema": "world", "id": "brasil-2026", "name": "Brasil 2026 (Séries A e B)",
        "description": "Pack comunitário: dados via openfootball + transfermarkt (salimt). Uso não-comercial.",
        "version": "1.2.0", "author": "Leonardo", "license": "CC-BY-4.0",
        "packageType": "database", "formatVersion": 1, "baseYear": 2026,
        "defaultActiveCompetitions": ["bra-serie-a", "bra-serie-b"],
    }, ensure_ascii=False, indent=2), encoding="utf-8")

    confs = [{"id": c, "name": c.upper()} for c in
             ("uefa", "conmebol", "concacaf", "afc", "caf", "ofc", "fifa")]
    (OUT / "confederations" / "confs.json").write_text(json.dumps(
        {"schema": "confederation", "items": confs}, indent=2), encoding="utf-8")

    def conf_of(name):
        if name in PAISES_LIGA:
            return PAISES_LIGA[name][1]
        for conf, cs in CONF_EXTRA.items():
            if name in cs:
                return conf
        return "fifa"

    countries = {"BRA": {"id": "BRA", "name": "Brasil", "confederation": "conmebol"}}

    def ensure_country(name):
        cid_ = PAISES_LIGA[name][0] if name in PAISES_LIGA else country_id(name)
        if cid_ not in countries:
            countries[cid_] = {"id": cid_, "name": name, "confederation": conf_of(name)}
        return cid_

    cities = parse_br_clubs()
    stadiums = parse_br_stadiums()
    logos = download_logos(
        [(slugify(re.sub(r"\s*\(\d+\)$", "", tm_clubs[cid]["club_name"])),
          tm_clubs[cid].get("logo_url", "")) for cid in match.values()],
        OUT / "assets" / "logos")

    cid_to_slug = {
        cid: slugify(re.sub(r"\s*\(\d+\)$", "", tm_clubs[cid]["club_name"]))
        for cid in match.values()
    }

    # Ranking de valor real (pra reputação/orçamento coerentes — não sortear
    # um Vasco mais rico que o Flamengo por acaso).
    club_real_value = {
        cid: sum(values.get(p["player_id"], 0.0) for p in players_by_club[cid])
        for cid in match.values()
    }
    value_rank = {cid: i for i, cid in enumerate(
        sorted(club_real_value, key=lambda c: -club_real_value[c]))}
    n_clubs = max(1, len(value_rank) - 1)

    teams, players, slug_by_of = [], [], {}
    for of_name in serie_a + serie_b:
        cid = match.get(of_name)
        if not cid:
            continue
        tm_name = re.sub(r"\s*\(\d+\)$", "", tm_clubs[cid]["club_name"])
        slug = slugify(tm_name)
        slug_by_of[of_name] = slug
        prim, sec = club_colors(slug)
        n_of, n_tm = norm(of_name), norm(tm_name)

        real_players = players_by_club[cid]
        real_value = club_real_value.get(cid, 0.0)
        valued_count = sum(1 for p in real_players if values.get(p["player_id"], 0.0) > 0)
        club_avg_value = real_value / valued_count if valued_count else 0.0

        squad_annual_wage = 0.0
        for p in real_players:
            born_ = p.get("date_of_birth") or ""
            age_ = 2026 - int(born_[:4]) if born_[:4].isdigit() else 26
            v_ = values.get(p["player_id"], 0.0)
            squad_annual_wage += max(v_ / 200.0, 500.0) if v_ > 0 else engine_annual_wage(
                derive_overall(0.0, age_, all_values, club_avg_value), age_)
        faltam = max(0, SQUAD_TARGET - len(real_players))
        squad_annual_wage += faltam * engine_annual_wage(GENERIC_OVERALL_HI, 24)

        wage_budget = max(round(squad_annual_wage * 1.65), 40_000)
        transfer_budget = max(round(real_value * 0.065), 60_000)
        finance = round(real_value * 0.35)

        rank = value_rank.get(cid, n_clubs)
        rep_hi = 900 - round(560 * rank / n_clubs)

        team = {
            "id": slug, "name": tm_name,
            "shortName": "".join(w[0] for w in tm_name.split()[:3]).upper(),
            "city": cities.get(n_of) or cities.get(n_tm) or "Brasil",
            "country": "BRA",
            "colors": {"primary": prim, "secondary": sec},
            "reputationRange": [max(220, rep_hi - 130), rep_hi],
            "financeRange": [round(finance * 0.85), round(finance * 1.15) + 1],
            "wageBudgetOverride": wage_budget,
            "transferBudgetOverride": transfer_budget,
            "manageable": faltam == 0,
        }
        st = stadiums.get(n_of) or stadiums.get(n_tm)
        if not st:
            team_tok = set(n_of.split()) | set(n_tm.split())
            for key, val in stadiums.items():
                if key and set(key.split()) <= team_tok:
                    st = val
                    break
        if not st:
            for frag, nome_st in ESTADIOS_EXTRA.items():
                if frag in slug:
                    st = (nome_st, None)
                    break
        if st:
            team["stadiumName"] = st[0]
            if st[1]:
                team["stadiumCapacity"] = st[1]
        if slug in logos:
            team["logo"] = logos[slug]
        teams.append(team)

        seen_pids: set[str] = set()
        for p in real_players:
            born = p.get("date_of_birth") or ""
            age = 2026 - int(born[:4]) if born[:4].isdigit() else 26
            full = re.sub(r"\s*\(\d+\)$", "", p["player_name"]).strip()
            parts = full.split()
            if not parts:
                continue
            pid = f"{slug}-{slugify(full)}"
            if pid in seen_pids:
                n_dup = 2
                while f"{pid}-{n_dup}" in seen_pids:
                    n_dup += 1
                pid = f"{pid}-{n_dup}"
            seen_pids.add(pid)
            contract_end = p.get("contract_expires") or ""
            loan_parent_cid = p.get("on_loan_from_club_id") or ""
            loan_parent_slug = cid_to_slug.get(loan_parent_cid)
            player_value = values.get(p["player_id"], 0.0)
            overall = derive_overall(player_value, age, all_values, club_avg_value)
            height_raw = p.get("height") or ""
            height_cm = None
            try:
                h = float(height_raw)
                if 140 <= h <= 210:
                    height_cm = round(h)
            except ValueError:
                pass
            players.append({
                "id": pid, "name": full,
                "firstName": parts[0], "lastName": " ".join(parts[1:]) or parts[0],
                "club": slug,
                "nationality": ensure_country(
                    re.split(r"\s{2,}", (p.get("citizenship") or "Brazil").strip())[0].strip() or "Brazil"),
                "position": map_position(p.get("main_position") or p.get("position") or ""),
                "footedness": {"left": "Left", "both": "Both"}.get((p.get("foot") or "").lower(), "Right"),
                **({"dateOfBirth": born} if born else {"age": age}),
                "overall": overall,
                "potential": derive_potential(overall, age, trajectories.get(p["player_id"])),
                **({"heightCm": height_cm} if height_cm else {}),
                **({"marketValue": round(player_value)} if player_value > 0 else {}),
                **({"contractEnd": contract_end} if re.match(r"^\d{4}-\d{2}-\d{2}$", contract_end) else {}),
                **({"loanFromClub": loan_parent_slug,
                    **({"loanEnd": loan_end} if re.match(r"^\d{4}-\d{2}-\d{2}$", loan_end := p.get("contract_there_expires") or "") else {})}
                   if loan_parent_slug and loan_parent_slug != slug else {}),
            })

        for i in range(faltam):
            players.append({
                "id": f"{slug}-generico-{i+1}",
                "club": slug, "nationality": "BRA",
                "position": GENERIC_POSITIONS[i % len(GENERIC_POSITIONS)],
                "age": 18 + (i % 15),
                "overall": GENERIC_OVERALL_LO + (i * 3) % (GENERIC_OVERALL_HI - GENERIC_OVERALL_LO + 1),
            })

    (OUT / "countries" / "paises.json").write_text(json.dumps(
        {"schema": "country", "items": sorted(countries.values(), key=lambda c: c["id"])},
        ensure_ascii=False, indent=1), encoding="utf-8")
    (OUT / "teams" / "brasil.json").write_text(
        json.dumps({"schema": "team", "items": teams}, ensure_ascii=False, indent=1), encoding="utf-8")
    (OUT / "players" / "brasil.json").write_text(
        json.dumps({"schema": "player", "items": players}, ensure_ascii=False, indent=1), encoding="utf-8")

    comps = [
        {
            "id": "bra-serie-a", "name": "Série A", "type": "League", "scope": "Domestic",
            "countryId": "BRA", "priority": 2,
            "format": {"kind": "LeagueTable", "legs": 2},
            "participants": {"explicit": [slug_by_of[n] for n in serie_a if n in slug_by_of]},
            "seasonStartMonth": 1, "seasonStartDay": 28,
        },
        {
            "id": "bra-serie-b", "name": "Série B", "type": "League", "scope": "Domestic",
            "countryId": "BRA", "priority": 1,
            "format": {"kind": "LeagueTable", "legs": 2},
            "participants": {"explicit": [slug_by_of[n] for n in serie_b if n in slug_by_of]},
            "seasonStartMonth": 1, "seasonStartDay": 28,
        },
        {
            "id": "copa-do-brasil", "name": "Copa do Brasil", "type": "Cup",
            "scope": "Domestic", "countryId": "BRA", "priority": 3,
            "format": {"kind": "Knockout"},
            "participants": {"selector": {"kind": "allInCountry", "country": "BRA"}},
        },
    ]
    ESTADUAIS = {
        "carioca": ("Campeonato Carioca", ["flamengo", "fluminense", "vasco", "botafogo-de", "volta-redonda"]),
        "paulista": ("Campeonato Paulista", ["palmeiras", "corinthians", "sao-paulo", "santos",
                                              "bragantino", "mirassol", "novorizontino", "guarani",
                                              "ponte-preta", "ituano", "botafogo-fc"]),
        "mineiro": ("Campeonato Mineiro", ["atletico-mineiro", "cruzeiro", "america-futebol", "athletic", "tombense"]),
        "gaucho": ("Campeonato Gaúcho", ["gremio", "internacional", "juventude", "brasil-de-pelotas", "gremio-esportivo"]),
    }
    all_slugs = [t["id"] for t in teams]
    for est_id, (est_nome, frags) in ESTADUAIS.items():
        membros = [s_ for s_ in all_slugs if any(f in s_ for f in frags)]
        if len(membros) >= 4:
            comps.append({
                "id": f"estadual-{est_id}", "name": est_nome, "type": "Cup",
                "scope": "Domestic", "countryId": "BRA", "priority": 1,
                "format": {"kind": "LeagueTable", "legs": 1},
                "participants": {"explicit": membros},
                "seasonStartMonth": 1, "seasonStartDay": 10,
            })
    (OUT / "competitions" / "brasil.json").write_text(
        json.dumps({"schema": "competition", "items": comps}, ensure_ascii=False, indent=2), encoding="utf-8")

    ovs = [p["overall"] for p in players]
    print(f"[ok] {len(teams)} clubes, {len(players)} jogadores → {OUT}")
    print(f"   overall: min {min(ovs)} · média {sum(ovs)//len(ovs)} · max {max(ovs)}")
    top = sorted(players, key=lambda p: -p["overall"])[:8]
    for p in top:
        print(f"   {p['overall']}  {p['name']}  ({p['club']})")


if __name__ == "__main__":
    main()
