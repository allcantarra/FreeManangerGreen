#!/usr/bin/env python3
"""Pack mundial: todas as ligas adultas com membership real no dataset transfermarkt.
~45 ligas, ~900 clubes, ~25k jogadores, escudos incluídos.

Uso:  python build_world_pack.py
Saída: data-pipeline/out/mundo-real/
"""

import csv
import json
import re
import sys
import unicodedata
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image


def extract_crest_colors(path: Path, n: int = 2) -> list[str] | None:
    """Two dominant kit colors from a real crest image, as hex strings.

    Downsamples, drops transparent pixels and the actual canvas background
    (sampled from the four corners, not a blanket "near-white" rule — a
    black-and-white crest like Juventus' has real white AS a kit color, and a
    blanket white exclusion would flatten it to black-on-black), quantizes to
    fight PNG compression noise, and returns the most frequent remaining
    color buckets. Real data straight from the club's own artwork — no manual
    color table needed for the thousands of clubs this world pack carries.
    """
    try:
        img = Image.open(path).convert("RGBA").resize((48, 48))
    except Exception:
        return None

    w, h = img.size
    corners = [img.getpixel((0, 0)), img.getpixel((w - 1, 0)), img.getpixel((0, h - 1)), img.getpixel((w - 1, h - 1))]
    bg_candidates = [(r, g, b) for r, g, b, a in corners if a >= 128]

    def is_background(r: int, g: int, b: int) -> bool:
        return any(abs(r - br) <= 12 and abs(g - bg) <= 12 and abs(b - bb) <= 12 for br, bg, bb in bg_candidates)

    counts: Counter[tuple[int, int, int]] = Counter()
    for r, g, b, a in img.getdata():
        if a < 128:
            continue
        if is_background(r, g, b):
            continue
        counts[(r // 24 * 24, g // 24 * 24, b // 24 * 24)] += 1

    if not counts:
        return None

    top = [rgb for rgb, _ in counts.most_common(n)]
    while len(top) < n:
        top.append(top[-1] if top else (100, 100, 100))
    return [f"#{r:02X}{g:02X}{b:02X}" for r, g, b in top]

sys.stdout.reconfigure(encoding="utf-8")

HERE = Path(__file__).parent
TM = HERE.parent.parent / "data-sources" / "football-datasets" / "datalake" / "transfermarkt"
KAGGLE = HERE.parent.parent / "data-sources" / "kaggle-transfermarkt"
CLUBELO_DIR = HERE.parent.parent / "data-sources" / "clubelo"
OUT = HERE / "out" / "mundo-real"

# País da liga -> (id do país, confederação). Os códigos batem com
# NATION_CODE_BY_NAME (= catálogo real do motor) de propósito — divergir daqui
# é o que causava ligas inteiras caindo no agrupamento errado de região.
PAISES_LIGA = {
    "England": ("ENG", "uefa"), "Spain": ("ES", "uefa"), "Italy": ("IT", "uefa"),
    "Germany": ("DE", "uefa"), "France": ("FR", "uefa"), "Portugal": ("PT", "uefa"),
    "Netherlands": ("NL", "uefa"), "Belgium": ("BE", "uefa"), "Türkiye": ("TR", "uefa"),
    "Brazil": ("BR", "conmebol"), "Argentina": ("AR", "conmebol"),
    "United States": ("US", "concacaf"), "Mexico": ("MX", "concacaf"),
    "Scotland": ("SCO", "uefa"), "Russia": ("RUS", "uefa"), "Ukraine": ("UA", "uefa"),
    "Greece": ("GR", "uefa"), "Poland": ("PL", "uefa"), "Switzerland": ("CH", "uefa"),
    "Denmark": ("DK", "uefa"), "Norway": ("NO", "uefa"), "Sweden": ("SE", "uefa"),
    "Austria": ("AT", "uefa"), "Croatia": ("HR", "uefa"),
    "Czech Republic": ("CZ", "uefa"), "Hungary": ("HU", "uefa"),
    "Slovakia": ("SK", "uefa"), "Japan": ("JP", "afc"), "Korea, South": ("KR", "afc"),
    # "Ireland" precisa do código real "IE" — o motor normaliza qualquer
    # team.country que soletre "ireland"/"irish" pra "IE" via
    # normalize_football_nation_code (domain::identity), então usar o slug
    # genérico ("IRELAND") deixava team.country e team.football_nation
    # divergentes e quebrava a validação de countryId da competição.
    "Ireland": ("IE", "uefa"),
    "China": ("CN", "afc"), "Australia": ("AU", "afc"), "Qatar": ("QA", "afc"),
    "Monaco": ("FR", "uefa"), "Wales": ("ENG", "uefa"),  # clubes em liga vizinha
}

# Confederação por nacionalidade (para países que só aparecem como nacionalidade)
CONF_EXTRA = {
    "conmebol": {"Uruguay", "Colombia", "Chile", "Paraguay", "Peru", "Ecuador",
                 "Venezuela", "Bolivia"},
    "concacaf": {"Canada", "Costa Rica", "Honduras", "Jamaica", "Panama", "Guatemala",
                 "El Salvador", "Haiti", "Trinidad and Tobago", "Cuba", "Curacao",
                 "Suriname", "Nicaragua", "Dominican Republic", "Puerto Rico",
                 "Martinique", "Guadeloupe", "Grenada", "Bermuda", "Barbados",
                 "St. Kitts & Nevis", "Saint-Martin", "Montserrat", "Guyana", "Belize",
                 "Antigua and Barbuda", "Aruba", "Bahamas", "Cayman Islands", "Dominica",
                 "St. Lucia", "St. Vincent and the Grenadines"},
    "caf": {"Nigeria", "Ghana", "Senegal", "Cameroon", "Morocco", "Algeria", "Tunisia",
            "Egypt", "Ivory Coast", "Cote d'Ivoire", "Mali", "Burkina Faso", "Guinea",
            "DR Congo", "Congo", "Angola", "Mozambique", "Zambia", "Zimbabwe", "Kenya",
            "Uganda", "Tanzania", "South Africa", "Gabon", "Benin", "Togo", "Gambia",
            "Guinea-Bissau", "Sierra Leone", "Liberia", "Cape Verde", "Comoros",
            "Madagascar", "Mauritania", "Niger", "Chad", "Sudan", "South Sudan",
            "Ethiopia", "Eritrea", "Somalia", "Libya", "Rwanda", "Burundi",
            "Equatorial Guinea", "Central African Republic", "Botswana", "Namibia",
            "Malawi", "Lesotho", "Eswatini", "Mauritius", "Djibouti", "Sao Tome and Principe"},
    "uefa": {"Albania", "Kosovo", "North Macedonia", "Serbia", "Bosnia-Herzegovina",
             "Montenegro", "Slovenia", "Romania", "Bulgaria", "Ireland",
             "Northern Ireland", "Iceland", "Finland", "Estonia", "Latvia", "Lithuania",
             "Belarus", "Moldova", "Georgia", "Armenia", "Azerbaijan", "Cyprus", "Malta",
             "Luxembourg", "Liechtenstein", "Andorra", "San Marino", "Faroe Islands",
             "Gibraltar", "Israel", "England", "Wales", "Scotland", "Kazakhstan"},
    "afc": {"Iran", "Iraq", "Saudi Arabia", "United Arab Emirates", "Kuwait", "Bahrain",
            "Oman", "Yemen", "Jordan", "Lebanon", "Syria", "Palestine",
            "Uzbekistan", "Tajikistan", "Turkmenistan", "Kyrgyzstan", "Kazakhstan",
            "Afghanistan", "Pakistan", "India", "Bangladesh", "Sri Lanka", "Nepal",
            "Thailand", "Vietnam", "Indonesia", "Malaysia", "Singapore", "Philippines",
            "Myanmar", "Cambodia", "Laos", "Hong Kong", "Chinese Taipei", "Macau",
            "Mongolia", "North Korea", "Korea, North", "Brunei", "Maldives", "Bhutan",
            "Timor-Leste", "Guam"},
    "ofc": {"New Zealand", "Fiji", "Papua New Guinea", "New Caledonia", "Tahiti",
            "Vanuatu", "Solomon Islands", "Samoa", "Tonga", "Cook Islands",
            "American Samoa"},
}

POS_MAP = [
    ("Goalkeeper", "Goalkeeper"), ("Centre-Back", "CenterBack"), ("Left-Back", "LeftBack"),
    ("Right-Back", "RightBack"), ("Defensive Midfield", "DefensiveMidfielder"),
    ("Central Midfield", "CentralMidfielder"), ("Attacking Midfield", "AttackingMidfielder"),
    ("Left Midfield", "LeftMidfielder"), ("Right Midfield", "RightMidfielder"),
    ("Left Winger", "LeftWinger"), ("Right Winger", "RightWinger"),
    ("Centre-Forward", "Striker"), ("Second Striker", "Striker"), ("Sweeper", "CenterBack"),
    ("Midfield", "CentralMidfielder"), ("Defender", "CenterBack"), ("Attack", "Striker"),
]

# Tamanho mínimo de elenco jogável; o que faltar de jogadores reais vira
# genérico fraco (overall baixo — time incompleto é time ruim, não médio).
SQUAD_TARGET = 20
GENERIC_OVERALL_LO = 38
GENERIC_OVERALL_HI = 52
GENERIC_POSITIONS = (
    ["Goalkeeper"] * 2
    + ["CenterBack", "LeftBack", "RightBack"] * 2
    + ["DefensiveMidfielder", "CentralMidfielder", "AttackingMidfielder"] * 2
    + ["LeftWinger", "RightWinger", "Striker"] * 2
)

PALETA = [("#C8102E", "#FFFFFF"), ("#003399", "#FFFFFF"), ("#006437", "#FFFFFF"),
          ("#000000", "#FFFFFF"), ("#FDB913", "#000000"), ("#6CABDD", "#FFFFFF"),
          ("#7A263A", "#5B9BD5"), ("#E30613", "#000000"), ("#132257", "#FFFFFF"),
          ("#FF6900", "#000000"), ("#5D2A8A", "#FFFFFF"), ("#00A550", "#000000")]


def map_position(tm_pos: str) -> str:
    for key, ofm in POS_MAP:
        if key in tm_pos:
            return ofm
    return "CentralMidfielder"


def slugify(s: str) -> str:
    s = unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower()
    return re.sub(r"-+", "-", re.sub(r"[^a-z0-9]", "-", s)).strip("-")


def norm(s: str) -> str:
    """Normaliza nome de clube pra comparação (usado no match satélite de
    base -> clube principal): sem acento, minúsculo, sem sufixos genéricos."""
    s = unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower()
    stop = {"fc", "cf", "cd", "ac", "sc", "se", "ec", "afc", "club", "clube", "de", "futebol"}
    return " ".join(w for w in re.split(r"\W+", s) if w and w not in stop)


# Códigos reais reconhecidos pelo motor (ofm_core::nations::NATION_CATALOG) —
# a maioria ISO-3166 alpha-2, com as exceções das home nations britânicas
# (ENG/SCO/WAL/NIR). O motor infere região/confederação de um time a partir
# de team.country/football_nation batendo contra esse catálogo; qualquer
# código fora dele cai no fallback "europe" — foi assim que ligas inteiras da
# Ásia/América do Sul apareciam agrupadas em "Europa" na seleção de clubes.
NATION_CODE_BY_NAME = {
    'Afghanistan': 'AF', 'Albania': 'AL', 'Algeria': 'DZ', 'American Samoa': 'AS',
    'Andorra': 'AD', 'Angola': 'AO', 'Anguilla': 'AI', 'Antigua and Barbuda': 'AG',
    'Argentina': 'AR', 'Armenia': 'AM', 'Aruba': 'AW', 'Australia': 'AU',
    'Austria': 'AT', 'Azerbaijan': 'AZ', 'Bahamas': 'BS', 'Bahrain': 'BH',
    'Bangladesh': 'BD', 'Barbados': 'BB', 'Belarus': 'BY', 'Belgium': 'BE',
    'Belize': 'BZ', 'Benin': 'BJ', 'Bermuda': 'BM', 'Bhutan': 'BT', 'Bolivia': 'BO',
    'Bosnia and Herzegovina': 'BA', 'Botswana': 'BW', 'Brazil': 'BR',
    'British Virgin Islands': 'VG', 'Brunei': 'BN', 'Bulgaria': 'BG',
    'Burkina Faso': 'BF', 'Burundi': 'BI', 'Cambodia': 'KH', 'Cameroon': 'CM',
    'Canada': 'CA', 'Cape Verde': 'CV', 'Cayman Islands': 'KY',
    'Central African Republic': 'CF', 'Chad': 'TD', 'Chile': 'CL', 'China': 'CN',
    'Chinese Taipei': 'TW', 'Colombia': 'CO', 'Comoros': 'KM', 'Congo': 'CG',
    'Cook Islands': 'CK', 'Costa Rica': 'CR', 'Croatia': 'HR', 'Cuba': 'CU',
    'Curaçao': 'CW', 'Cyprus': 'CY', 'Czechia': 'CZ', 'DR Congo': 'CD',
    'Denmark': 'DK', 'Djibouti': 'DJ', 'Dominica': 'DM', 'Dominican Republic': 'DO',
    'Ecuador': 'EC', 'Egypt': 'EG', 'El Salvador': 'SV', 'England': 'ENG',
    'Equatorial Guinea': 'GQ', 'Eritrea': 'ER', 'Estonia': 'EE', 'Eswatini': 'SZ',
    'Ethiopia': 'ET', 'Faroe Islands': 'FO', 'Fiji': 'FJ', 'Finland': 'FI',
    'France': 'FR', 'Gabon': 'GA', 'Gambia': 'GM', 'Georgia': 'GE',
    'Germany': 'DE', 'Ghana': 'GH', 'Gibraltar': 'GI', 'Greece': 'GR',
    'Grenada': 'GD', 'Guam': 'GU', 'Guatemala': 'GT', 'Guinea': 'GN',
    'Guinea-Bissau': 'GW', 'Guyana': 'GY', 'Haiti': 'HT', 'Honduras': 'HN',
    'Hong Kong': 'HK', 'Hungary': 'HU', 'Iceland': 'IS', 'India': 'IN',
    'Indonesia': 'ID', 'Iran': 'IR', 'Iraq': 'IQ', 'Ireland': 'IE',
    'Israel': 'IL', 'Italy': 'IT', 'Ivory Coast': 'CI', 'Jamaica': 'JM',
    'Japan': 'JP', 'Jordan': 'JO', 'Kazakhstan': 'KZ', 'Kenya': 'KE',
    'Kosovo': 'XK', 'Kuwait': 'KW', 'Kyrgyzstan': 'KG', 'Laos': 'LA',
    'Latvia': 'LV', 'Lebanon': 'LB', 'Lesotho': 'LS', 'Liberia': 'LR',
    'Libya': 'LY', 'Liechtenstein': 'LI', 'Lithuania': 'LT', 'Luxembourg': 'LU',
    'Macau': 'MO', 'Madagascar': 'MG', 'Malawi': 'MW', 'Malaysia': 'MY',
    'Maldives': 'MV', 'Mali': 'ML', 'Malta': 'MT', 'Mauritania': 'MR',
    'Mauritius': 'MU', 'Mexico': 'MX', 'Moldova': 'MD', 'Mongolia': 'MN',
    'Montenegro': 'ME', 'Montserrat': 'MS', 'Morocco': 'MA', 'Mozambique': 'MZ',
    'Myanmar': 'MM', 'Namibia': 'NA', 'Nepal': 'NP', 'Netherlands': 'NL',
    'New Caledonia': 'NC', 'New Zealand': 'NZ', 'Nicaragua': 'NI', 'Niger': 'NE',
    'Nigeria': 'NG', 'North Korea': 'KP', 'North Macedonia': 'MK',
    'Northern Ireland': 'NIR', 'Norway': 'NO', 'Oman': 'OM', 'Pakistan': 'PK',
    'Palestine': 'PS', 'Panama': 'PA', 'Papua New Guinea': 'PG', 'Paraguay': 'PY',
    'Peru': 'PE', 'Philippines': 'PH', 'Poland': 'PL', 'Portugal': 'PT',
    'Puerto Rico': 'PR', 'Qatar': 'QA', 'Romania': 'RO', 'Rwanda': 'RW',
    'Saint Kitts and Nevis': 'KN', 'Saint Lucia': 'LC',
    'Saint Vincent and the Grenadines': 'VC', 'Samoa': 'WS', 'San Marino': 'SM',
    'Saudi Arabia': 'SA', 'Scotland': 'SCO', 'Senegal': 'SN', 'Serbia': 'RS',
    'Seychelles': 'SC', 'Sierra Leone': 'SL', 'Singapore': 'SG', 'Slovakia': 'SK',
    'Slovenia': 'SI', 'Solomon Islands': 'SB', 'Somalia': 'SO',
    'South Africa': 'ZA', 'South Korea': 'KR', 'South Sudan': 'SS', 'Spain': 'ES',
    'Sri Lanka': 'LK', 'Sudan': 'SD', 'Suriname': 'SR', 'Sweden': 'SE',
    'Switzerland': 'CH', 'Syria': 'SY', 'São Tomé and Príncipe': 'ST',
    'Tahiti': 'PF', 'Tajikistan': 'TJ', 'Tanzania': 'TZ', 'Thailand': 'TH',
    'Timor-Leste': 'TL', 'Togo': 'TG', 'Tonga': 'TO', 'Trinidad and Tobago': 'TT',
    'Tunisia': 'TN', 'Turkmenistan': 'TM', 'Turks and Caicos Islands': 'TC',
    'Türkiye': 'TR', 'U.S. Virgin Islands': 'VI', 'Uganda': 'UG', 'Ukraine': 'UA',
    'United Arab Emirates': 'AE', 'United States': 'US', 'Uruguay': 'UY',
    'Uzbekistan': 'UZ', 'Vanuatu': 'VU', 'Venezuela': 'VE', 'Vietnam': 'VN',
    'Wales': 'WAL', 'Yemen': 'YE', 'Zambia': 'ZM', 'Zimbabwe': 'ZW',
}

# Grafias divergentes entre o dataset transfermarkt/openfootball e os nomes
# oficiais do catálogo do motor.
NATION_NAME_ALIASES = {
    "korea, south": "South Korea", "korea, north": "North Korea",
    "czech republic": "Czechia", "cote d'ivoire": "Ivory Coast",
    "bosnia-herzegovina": "Bosnia and Herzegovina", "brunei darussalam": "Brunei",
    "hongkong": "Hong Kong", "macao": "Macau",
    "sao tome and principe": "São Tomé and Príncipe",
    "southern sudan": "South Sudan", "the gambia": "Gambia", "curacao": "Curaçao",
    "st. kitts & nevis": "Saint Kitts and Nevis", "st. lucia": "Saint Lucia",
    "st. vincent & grenadinen": "Saint Vincent and the Grenadines",
    "st. vincent and the grenadines": "Saint Vincent and the Grenadines",
    "turks- and caicosinseln": "Turks and Caicos Islands",
    "american virgin islands": "U.S. Virgin Islands",
}


def country_id(name: str) -> str:
    canonical = NATION_NAME_ALIASES.get(name.strip().lower(), name)
    code = NATION_CODE_BY_NAME.get(canonical)
    if code:
        return code
    # Território sem entrada própria no catálogo do motor (ex.: Guernsey,
    # Martinique) — cai no fallback e fica agrupado em "Europa" por padrão
    # (mesmo comportamento do motor pra código desconhecido); não afeta
    # nenhum dos países com liga jogável.
    return slugify(name).upper()[:24] or "XXX"


def season_of(date_str: str) -> int | None:
    """Temporada (ano de início) de uma data 'YYYY-MM-DD' — jogos de
    jan-jun contam pra temporada que começou no ano anterior (europeu
    padrão ago-mai; folga de um mês pros calendários que começam em julho)."""
    m = re.match(r"^(\d{4})-(\d{2})-", date_str or "")
    if not m:
        return None
    year, month = int(m.group(1)), int(m.group(2))
    return year if month >= 7 else year - 1


def norm_person_name(s: str) -> str:
    """Normaliza nome de PESSOA pra comparação: sem acento, minúsculo, sem
    pontuação — sem tirar palavras (diferente de norm(), que é pra clube)."""
    s = unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower()
    return " ".join(re.split(r"\W+", s)).strip()


def load_real_career_index(
    slug_by_cid: dict[str, str], name_by_cid: dict[str, str]
) -> tuple[dict[str, list[dict]], dict[tuple[str, str], list[dict]]]:
    """Carrega o histórico REAL de carreira (temporada a temporada, jogos
    reais) do dataset Kaggle dcaribou/transfermarkt-datasets e agrega por
    jogador+temporada+clube. Só entra no pacote quando o clube da temporada
    também existe no nosso banco (senão o motor não teria pra quem apontar
    o CareerEntry); temporadas em clubes de fora do nosso pack ficam de fora
    — melhor não ter a temporada do que referenciar um time inexistente.

    Retorna dois índices: por ID do Transfermarkt (o principal — mesmos IDs
    nos dois datasets) e por (nome normalizado, data de nascimento) — usado
    como fallback pra jogador cujo ID não bateu mas é claramente a mesma
    pessoa (nome E data de nascimento iguais; nome sozinho arrisca demais
    confundir homônimos).

    Sem essa fonte (arquivo ausente), retorna tudo vazio e o pipeline segue
    como antes — o motor cobre a lacuna com o gerador sintético (com o
    filtro de idade mínima já aplicado, então nunca inventa temporada antes
    do jogador poder ter debutado)."""
    path = KAGGLE / "appearances.csv"
    if not path.exists():
        return {}, {}

    # (player_id, season, club_id) -> [apps, goals, assists]
    agg: dict[tuple[str, int, str], list[int]] = {}
    with open(path, encoding="utf-8", errors="ignore") as f:
        reader = csv.DictReader(f)
        for row in reader:
            season = season_of(row.get("date") or "")
            pid = row.get("player_id")
            cid = row.get("player_club_id")
            if season is None or not pid or not cid:
                continue
            key = (pid, season, cid)
            bucket = agg.setdefault(key, [0, 0, 0])
            bucket[0] += 1
            bucket[1] += int(row.get("goals") or 0)
            bucket[2] += int(row.get("assists") or 0)

    by_pid: dict[str, list[dict]] = defaultdict(list)
    skipped_unknown_club = 0
    for (pid, season, cid), (apps, goals, assists) in agg.items():
        slug = slug_by_cid.get(cid)
        if not slug:
            skipped_unknown_club += 1
            continue
        by_pid[pid].append({
            "season": season, "teamId": slug, "teamName": name_by_cid[cid],
            "appearances": apps, "goals": goals, "assists": assists,
        })
    for entries in by_pid.values():
        entries.sort(key=lambda e: e["season"])
    print(f"[ok] histórico real de carreira (por ID): {len(by_pid)} jogadores, "
          f"{sum(len(v) for v in by_pid.values())} temporadas "
          f"({skipped_unknown_club} temporadas descartadas — clube fora do nosso pack)")

    # Fallback nome+nascimento — só pros IDs que já têm carreira agregada
    # acima (senão a chave nem existiria pra valer a pena indexar).
    by_name_dob: dict[tuple[str, str], list[dict]] = {}
    players_path = KAGGLE / "players.csv"
    if players_path.exists() and by_pid:
        with open(players_path, encoding="utf-8", errors="ignore") as f:
            reader = csv.DictReader(f)
            for row in reader:
                pid = row.get("player_id")
                if pid not in by_pid:
                    continue
                name = row.get("name") or ""
                dob = (row.get("date_of_birth") or "")[:10]
                if not name or not dob:
                    continue
                by_name_dob[(norm_person_name(name), dob)] = by_pid[pid]
        print(f"[ok] índice de fallback nome+nascimento: {len(by_name_dob)} entradas")

    return dict(by_pid), by_name_dob


def load_real_team_history_index(slug_by_cid: dict[str, str]) -> dict[str, list[dict]]:
    """Carrega o histórico REAL de temporada por clube (posição na tabela,
    V/E/D, gols) do team_competitions_seasons.csv do próprio salimt/
    football-datasets — dado real, já baixado, nunca usado até agora.

    Um clube pode ter várias linhas na mesma temporada (liga + copas
    continentais etc.) — fica só a de mais partidas (season_total_matches),
    que é a campanha de liga de verdade, não uma copa de poucos jogos."""
    path = TM / "team_competitions_seasons" / "team_competitions_seasons.csv"
    if not path.exists():
        return {}

    best: dict[tuple[str, int], dict] = {}
    with open(path, encoding="utf-8", errors="ignore") as f:
        reader = csv.DictReader(f)
        for row in reader:
            cid = row.get("club_id")
            try:
                season = int(row.get("season_id") or "")
                played = int(row.get("season_total_matches") or 0)
                rank = int(row.get("season_rank") or "")
            except ValueError:
                continue
            if not cid or played <= 0:
                continue
            key = (cid, season)
            if key in best and best[key]["played"] >= played:
                continue
            best[key] = {
                "season": season, "leaguePosition": rank, "played": played,
                "won": int(row.get("season_wins") or 0),
                "drawn": int(row.get("season_draws") or 0),
                "lost": int(row.get("season_losses") or 0),
                "goalsFor": int(row.get("season_goals_for") or 0),
                "goalsAgainst": int(row.get("season_goals_against") or 0),
                "competitionName": (row.get("competition_name") or "").strip() or None,
            }

    by_cid: dict[str, list[dict]] = defaultdict(list)
    skipped_unknown_club = 0
    for (cid, _season), entry in best.items():
        slug = slug_by_cid.get(cid)
        if not slug:
            skipped_unknown_club += 1
            continue
        by_cid[slug].append(entry)
    for entries in by_cid.values():
        entries.sort(key=lambda e: e["season"])
    print(f"[ok] histórico real de clube: {len(by_cid)} clubes, "
          f"{sum(len(v) for v in by_cid.values())} temporadas "
          f"({skipped_unknown_club} descartadas — clube fora do nosso pack)")
    return dict(by_cid)


# Rating real (escala tipo Elo de xadrez — clube fraco ~600, elite mundial
# ~2100) — mesma faixa observada no ClubElo real. Reaproveitado tanto pro
# clube batido no ClubElo quanto pra fórmula estimada do resto do mundo, pra
# tudo cair na MESMA régua antes de converter pra escala interna do motor.
ELO_LO, ELO_HI = 600.0, 2100.0
# log10(valor de elenco em milhões) -> Elo estimado, calibrado com 2 âncoras
# reais: Flamengo/Palmeiras (~150M) ~1800 (melhor da CONMEBOL hoje); clube
# regional fraco (~0.3M) ~820. Sozinha, sem regra por confederação, essa
# curva também reproduz Série B (~15M) em ~1430 e gigante europeu (~1.3B)
# em ~2100+ — bate com o ClubElo real por coincidência de ordem de grandeza,
# não por ajuste manual país a país.
_ELO_LOG_A, _ELO_LOG_B = 1009.5, 363.3


def estimate_elo_from_value(value_eur: float) -> float:
    value_millions = max(value_eur / 1_000_000.0, 0.001)
    import math
    return _ELO_LOG_A + _ELO_LOG_B * math.log10(value_millions)


def elo_to_reputation(elo: float) -> int:
    """Mapeia um Elo (real ou estimado) pra escala interna 0-999 do motor
    (mantém headroom 30..970 pra evolução orgânica de jogo — campeão
    inesperado ainda pode superar o teto real de hoje)."""
    clamped = max(ELO_LO, min(ELO_HI, elo))
    frac = (clamped - ELO_LO) / (ELO_HI - ELO_LO)
    return round(30 + frac * (970 - 30))


CLUBELO_COUNTRY_TO_OURS = {
    "ENG": "ENG", "SCO": "SCO", "WAL": "WAL", "NIR": "NIR", "ESP": "ES", "GER": "DE",
    "ITA": "IT", "FRA": "FR", "NED": "NL", "POR": "PT", "TUR": "TR", "BEL": "BE",
    "AUT": "AT", "SUI": "CH", "POL": "PL", "CZE": "CZ", "GRE": "GR", "DEN": "DK",
    "NOR": "NO", "SWE": "SE", "UKR": "UA", "CRO": "HR", "HUN": "HU", "IRL": "IE",
    "SVN": "SI", "SRB": "RS", "BUL": "BG", "ROM": "RO", "MOL": "MD", "BLR": "BY",
    "LAT": "LV", "LIT": "LT", "EST": "EE", "ISL": "IS", "ISR": "IL", "CYP": "CY",
    "MLT": "MT", "LUX": "LU", "GEO": "GE", "ARM": "AM", "AZE": "AZ", "KAZ": "KZ",
    "ALB": "AL", "AND": "AD", "BHZ": "BA", "FAR": "FO", "GIB": "GI", "KOS": "XK",
    "LIE": "LI", "MAC": "MK", "MNT": "ME", "SLK": "SK", "SMR": "SM", "RUS": "RUS",
}

# Abreviações do ClubElo que a normalização simples (sem acento/stopword)
# não resolve sozinha — nome completo real do clube pra bater com o nosso.
CLUBELO_NAME_ALIASES = {
    "man city": "manchester city", "man united": "manchester united",
    "man utd": "manchester united", "wolves": "wolverhampton wanderers",
    "qpr": "queens park rangers", "fc kobenhavn": "fc copenhagen",
    "koeln": "koln", "nuernberg": "nurnberg", "moskva": "moscow",
    "praha": "prague", "st truiden": "sint truiden",
    "st gillis": "union saint gilloise", "bodoe glimt": "bodo glimt",
    "crvena zvezda": "red star belgrade",
}


def _clubelo_norm(name: str) -> str:
    n = norm(name)
    for k, v in CLUBELO_NAME_ALIASES.items():
        n = n.replace(k, v)
    return n


def load_clubelo_index(
    slug_by_cid: dict[str, str],
    name_by_cid: dict[str, str],
    country_by_cid: dict[str, str],
    values: dict[str, float],
    players_by_club: dict[str, list[dict]],
) -> dict[str, float]:
    """Rating REAL (Elo) por clube — snapshot do ClubElo (clubelo.com),
    salvo em data-sources/clubelo/. Casa por nome normalizado + país; quando
    mais de um clube nosso bate com o mesmo nome (ex.: reservas/sub-times
    com nome parecido), fica o de maior valor de elenco real (o clube
    famoso rastreado pelo ClubElo quase nunca é o time B).

    Sem o arquivo, retorna vazio — reputação cai inteira no fallback por
    valor de elenco (estimate_elo_from_value), sem quebrar nada."""
    files = sorted(CLUBELO_DIR.glob("clubelo-*.csv")) if CLUBELO_DIR.exists() else []
    if not files:
        return {}
    path = files[-1]

    by_country: dict[str, list[str]] = defaultdict(list)
    for cid, country in country_by_cid.items():
        by_country[country].append(cid)

    def squad_value(cid: str) -> float:
        return sum(values.get(p["player_id"], 0.0) for p in players_by_club.get(cid, []))

    elo_by_cid: dict[str, float] = {}
    matched = 0
    with open(path, encoding="utf-8", errors="ignore") as f:
        for row in csv.DictReader(f):
            country = CLUBELO_COUNTRY_TO_OURS.get(row["Country"], row["Country"])
            try:
                elo = float(row["Elo"])
            except (KeyError, ValueError):
                continue
            nn = _clubelo_norm(row["Club"])
            candidates = by_country.get(country, [])
            pool = [cid for cid in candidates if _clubelo_norm(name_by_cid[cid]) == nn]
            if not pool:
                pool = [
                    cid for cid in candidates
                    if nn in _clubelo_norm(name_by_cid[cid]) or _clubelo_norm(name_by_cid[cid]) in nn
                ]
            if not pool:
                continue
            best_cid = max(pool, key=squad_value)
            elo_by_cid[best_cid] = elo
            matched += 1
    print(f"[ok] reputação real (ClubElo, {path.name}): {matched}/{sum(1 for _ in open(path, encoding='utf-8'))-1} "
          f"linhas casadas com {matched} clubes nossos")
    return elo_by_cid


def derive_overall(value: float, age: int, values_sorted: list[float], club_avg_value: float = 0.0) -> int:
    # Escala logarítmica sobre o valor de mercado absoluto (em milhões), não
    # percentil de ranking: com ~19k jogadores a cauda é tão comprida que
    # qualquer um acima de ~15M já caía no "top 5%" e ganhava quase a mesma
    # nota que um Mbappé de 180M — a fórmula por percentil não separava
    # craque de titular de bom nível. log10 preserva a distância real de
    # ordem de grandeza ao longo de toda a faixa de valores.
    # Calibração: ~175M -> ~93 (Mbappé/Vinícius); ~0.15M -> ~44 (piso).
    import math
    if value <= 0:
        # Sem avaliação individual (comum em ligas menores): usa o peso do
        # clube (valor médio do elenco) como sinal — um reserva do Real
        # Madrid sem valor cadastrado ainda é melhor que o titular de um
        # clube pequeno sem valor cadastrado.
        base = 46.0 + (8.0 * math.log10(club_avg_value / 1_000_000 + 0.2) if club_avg_value > 0 else 0.0)
        base = max(42.0, min(62.0, base))
    else:
        base = 59.24 + 17.28 * math.log10(value / 1_000_000 + 0.15)
    if age >= 33:
        base -= 2
    return max(45, min(99, round(base)))


def engine_market_value(overall: int, age: int) -> float:
    """Replica exata da fórmula do motor (generation.rs) — precisamos prever o
    valor/salário sintético que CADA jogador vai receber em jogo, pra calibrar
    o orçamento do clube em cima do que ele realmente vai precisar pagar."""
    age_factor = 1.5 if age <= 23 else 1.2 if age <= 28 else 0.8 if age <= 32 else 0.4
    return (overall ** 2) * 500.0 * age_factor


def engine_annual_wage(overall: int, age: int) -> float:
    return max(engine_market_value(overall, age) / 200.0, 500.0)


def load_value_trajectories(tm_dir: Path) -> dict[str, float]:
    """player_id -> razão (valor atual / valor de ~2 anos atrás).
    >1 = subindo (potencial extra), <1 = caindo (teto já batido)."""
    from collections import defaultdict
    from datetime import date, timedelta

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
        target = latest_date - timedelta(days=700)  # ~23 meses atrás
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
    """Curva do jogador: bônus por idade (como o motor já faz) modulado pela
    trajetória REAL de valor de mercado — quem está disparando de valor tem
    mais teto pela frente que um jogador estagnado com o mesmo overall/idade."""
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


GROUP_FRAGMENT = re.compile(
    r"\s*[-–]?\s*(Girone|Group|Grupo|Gruppe|Group[oe]?|Skupina|Grupa)\s+[A-Z0-9]+\s*$",
    re.IGNORECASE,
)


def merged_competition_key(competition_name: str, country_name: str) -> tuple[str, str]:
    """Colapsa fragmentos regionais do mesmo campeonato ('Serie C - Girone A/B/C',
    'Serie C - Girone A' etc.) numa única competição real por país, em vez de
    3 ligas de 4-5 clubes cada (pequenas demais pra validar) ou uma liga
    genérica inventada."""
    base = GROUP_FRAGMENT.sub("", competition_name).strip()
    return (base or competition_name, country_name)


def build_real_leagues(tm_dir: Path, min_clubes: int = 8) -> dict[str, tuple]:
    """Toda competição REAL (nome+país do próprio dado, nunca um rótulo
    inventado) com pelo menos `min_clubes` clubes de elenco conhecido.
    Retorna club_id -> (tier, league_id, row) — tier deriva do nome (contém
    dígito/"2"/"B"/"Segunda" etc. → segunda divisão; senão primeira)."""
    best: dict[str, dict] = {}
    with open(tm_dir / "team_details" / "team_details.csv", encoding="utf-8", errors="ignore") as f:
        for r in csv.DictReader(f):
            cid = r["club_id"]
            if r["competition_name"] and r["country_name"] and r["club_name"]:
                if cid not in best or r["season_id"] > best[cid]["season_id"]:
                    best[cid] = r

    groups: dict[tuple[str, str], list[str]] = defaultdict(list)
    for cid, r in best.items():
        groups[merged_competition_key(r["competition_name"], r["country_name"])].append(cid)

    lower_tier_hint = re.compile(
        r"\b(2|II|B|Segunda|Segund[ae]|Zweite|Bundesliga\s*2|Serie\s*B|"
        r"Nacional|Championship|League\s*One|League\s*Two|Segunda\s*Divis)\b",
        re.IGNORECASE,
    )
    # club_id -> (tier, league_id, row, comp_name, real_league_size). Ligas
    # pequenas demais pra validar sozinhas (<min_clubes) NÃO são descartadas
    # aqui — ficam marcadas (real_league_size < min_clubes) e o main() as
    # agrupa num balde inativo por país, sem perder o clube.
    club_league: dict[str, tuple] = {}
    grandes, pequenas = 0, 0
    for (comp_name, country_name), cids in groups.items():
        tier = 2 if lower_tier_hint.search(comp_name) else 1
        league_id = slugify(f"{country_name}-{comp_name}")
        tamanho = len(cids)
        if tamanho >= min_clubes:
            grandes += tamanho
        else:
            pequenas += tamanho
        for cid in cids:
            club_league[cid] = (tier, league_id, best[cid], comp_name, tamanho, country_name)
    print(f"[ok] {len({lid for _, lid, _, _, _, _ in club_league.values()})} competições reais "
          f"({grandes} clubes em ligas com {min_clubes}+ membros, {pequenas} clubes em "
          f"ligas pequenas demais pra validar sozinhas — vão pro balde inativo por país)")
    return club_league


def find_orphan_clubs(tm_dir: Path, known_club_ids: set[str]) -> dict[str, tuple]:
    """Clubes que só existem como 'clube atual' de algum jogador em
    player_profiles.csv — sem registro em team_details.csv (sem país/nome
    oficial próprio). País inferido pela nacionalidade mais comum do elenco;
    exige maioria simples pra confiar no palpite. Sempre volta sem
    competition_name (tamanho=0) — vão direto pro balde inativo por país,
    nunca pra uma liga "real" (não sabemos qual é a liga deles de verdade)."""
    from collections import Counter

    # Clubes cujo elenco real é majoritariamente estrangeiro (contratações
    # caras de fora) — a inferência por nacionalidade nunca vai bater pra
    # eles (ex.: Al-Hilal tem só 22% de uma nacionalidade só). Nomes bem
    # conhecidos o suficiente pra confiar sem heurística.
    KNOWN_ORPHAN_COUNTRY = {
        "al-hilal sfc": "Saudi Arabia", "al-nassr fc": "Saudi Arabia",
        "al-ittihad club": "Saudi Arabia", "al-ahli sc": "Saudi Arabia",
        "al-ahli sfc": "Saudi Arabia", "al-shabab fc": "Saudi Arabia",
        "al-ettifaq fc": "Saudi Arabia", "al-taawoun fc": "Saudi Arabia",
        "al-fateh sc": "Saudi Arabia", "damac fc": "Saudi Arabia",
        "al-riyadh sc": "Saudi Arabia", "al-fayha fc": "Saudi Arabia",
        "al-khaleej fc": "Saudi Arabia", "al-akhdoud club": "Saudi Arabia",
        "al-orobah fc": "Saudi Arabia", "al-najma sc": "Saudi Arabia",
        "al-qadsiah fc": "Saudi Arabia", "neom sc": "Saudi Arabia",
    }

    rows_by_club: dict[str, list[dict]] = defaultdict(list)
    with open(tm_dir / "player_profiles" / "player_profiles.csv", encoding="utf-8", errors="ignore") as f:
        for r in csv.DictReader(f):
            cid = r["current_club_id"]
            if cid and cid not in known_club_ids and not r.get("date_of_death"):
                rows_by_club[cid].append(r)

    orphans: dict[str, tuple] = {}
    for cid, rows in rows_by_club.items():
        name = re.sub(r"\s*\(\d+\)$", "", (rows[0].get("current_club_name") or "").strip())
        if not name:
            continue
        known = KNOWN_ORPHAN_COUNTRY.get(name.lower())
        if known:
            country = known
        else:
            nats = Counter(
                re.split(r"\s{2,}", (r.get("citizenship") or "").strip())[0].strip()
                for r in rows if r.get("citizenship")
            )
            nats.pop("", None)
            if not nats:
                continue
            country, count = nats.most_common(1)[0]
            if count / sum(nats.values()) < 0.3:
                continue  # elenco misto demais pra confiar no palpite de país
        row = {"club_name": name, "country_name": country, "logo_url": "", "season_id": "0"}
        # league_id precisa ser único POR PAÍS aqui — se todo órfão do mundo
        # dividisse a mesma chave vazia, o agrupamento por país mais adiante
        # (league_members/league_meta, ambos indexados por league_id) colide
        # e todos os órfãos, de qualquer país, acabam caindo juntos no balde
        # de UM país só (o último processado no loop).
        orphans[cid] = (1, f"orfaos-{slugify(country)}", row, None, 0, country)
    return orphans


YOUTH_SATELLITE_RE = re.compile(r"\b(U1[4-9]|U2[0-3])\b")


def strip_youth_suffix(name: str) -> str:
    return re.sub(r"\s*\(\d+\)\s*$", "", re.sub(r"\b(U1[4-9]|U2[0-3])\b", "", name)).strip()


def main() -> None:
    club_league_raw = build_real_leagues(TM)

    # ── clubes órfãos: só existem como "clube atual" de algum jogador, sem
    # registro próprio no team_details.csv (ex.: Duque de Caxias, Ituano,
    # Bangu). País inferido pela nacionalidade predominante do elenco.
    # Sempre entram sem competição real — vão pro balde inativo por país.
    orphans = find_orphan_clubs(TM, set(club_league_raw.keys()))
    print(f"[ok] {len(orphans)} clubes órfãos recuperados (sem registro em team_details, "
          f"país inferido pela nacionalidade do elenco)")
    club_league_raw = {**club_league_raw, **orphans}

    # ── clubes-satélite de base (Arsenal U21, Atalanta U17...) não são
    # clubes de verdade — são a academia de um clube que já está no pack.
    # Redireciona os jogadores pro clube principal como promessa (youth),
    # em vez de criar um "clube" fantasma duplicado.
    youth_satellites: dict[str, str] = {}  # club_id do satélite -> club_id do clube-mãe
    by_country_name: dict[tuple[str, str], str] = {}
    for cid, (_, _, row, _name, _size, country) in club_league_raw.items():
        base_name = re.sub(r"\s*\(\d+\)\s*$", "", row["club_name"]).strip()
        if not YOUTH_SATELLITE_RE.search(base_name):
            by_country_name[(country, norm(base_name))] = cid
    for cid, (_, _, row, _name, _size, country) in club_league_raw.items():
        base_name = re.sub(r"\s*\(\d+\)\s*$", "", row["club_name"]).strip()
        if YOUTH_SATELLITE_RE.search(base_name):
            parent_name = strip_youth_suffix(base_name)
            parent_cid = by_country_name.get((country, norm(parent_name)))
            if parent_cid and parent_cid != cid:
                youth_satellites[cid] = parent_cid
    print(f"[ok] {len(youth_satellites)} clubes-satélite de base redirecionados pra academia "
          f"do clube principal (dos {sum(1 for _,_,r,*_ in club_league_raw.values() if YOUTH_SATELLITE_RE.search(r['club_name']))} encontrados)")

    club_league = {cid: (tier, lid, row, country) for cid, (tier, lid, row, _name, _size, country)
                   in club_league_raw.items() if cid not in youth_satellites}
    league_names = {lid: name for _, (_, lid, _, name, _size, _c) in club_league_raw.items()}
    league_size = {}
    for _, (_, lid, _, _name, size, _c) in club_league_raw.items():
        league_size[lid] = size

    # ── valores de mercado ──
    values: dict[str, float] = {}
    with open(TM / "player_latest_market_value" / "player_latest_market_value.csv",
              encoding="utf-8", errors="ignore") as f:
        for r in csv.DictReader(f):
            try:
                values[r["player_id"]] = float(r["value"])
            except ValueError:
                pass

    # ── jogadores dos clubes selecionados (+ jogadores dos satélites de base,
    # redirecionados como promessa do clube principal) ──
    players_by_club: dict[str, list[dict]] = defaultdict(list)
    with open(TM / "player_profiles" / "player_profiles.csv", encoding="utf-8", errors="ignore") as f:
        for r in csv.DictReader(f):
            cid = r["current_club_id"]
            if r.get("date_of_death"):
                continue
            if cid in club_league:
                players_by_club[cid].append(r)
            elif cid in youth_satellites:
                r = dict(r)
                r["_youth"] = True
                players_by_club[youth_satellites[cid]].append(r)

    # clube precisa de pelo menos 1 jogador real (ou promessa de base) pra
    # ter base de dados de verdade; o resto do elenco vira genérico.
    antes = len(club_league)
    club_league = {cid: v for cid, v in club_league.items() if len(players_by_club[cid]) >= 1}
    print(f"[ok] {len(club_league)}/{antes} clubes têm pelo menos 1 jogador real "
          f"({antes - len(club_league)} sem nenhum, descartados)")

    all_values = sorted(v for cid in club_league for p in players_by_club[cid]
                        if (v := values.get(p["player_id"], 0.0)) > 0)
    trajectories = load_value_trajectories(TM)
    print(f"trajetórias de valor carregadas: {len(trajectories)}")

    # ── emissão ──
    for sub in ("confederations", "countries", "teams", "players", "competitions"):
        (OUT / sub).mkdir(parents=True, exist_ok=True)

    confs = [{"id": c, "name": c.upper()} for c in
             ("uefa", "conmebol", "concacaf", "afc", "caf", "ofc", "fifa")]
    (OUT / "confederations" / "confs.json").write_text(json.dumps(
        {"schema": "confederation", "items": confs}, indent=2), encoding="utf-8")

    def conf_of(country_name: str) -> str:
        if country_name in PAISES_LIGA:
            return PAISES_LIGA[country_name][1]
        for conf, countries in CONF_EXTRA.items():
            if country_name in countries:
                return conf
        return "fifa"

    # países: das ligas + de todas as nacionalidades encontradas
    countries: dict[str, dict] = {}

    def ensure_country(name: str) -> str:
        if name in PAISES_LIGA:
            cid_ = PAISES_LIGA[name][0]
        else:
            cid_ = country_id(name)
        if cid_ not in countries:
            countries[cid_] = {"id": cid_, "name": name, "confederation": conf_of(name)}
        return cid_

    # ── times e jogadores ──
    slug_by_cid: dict[str, str] = {}
    used_slugs: set[str] = set()
    teams, players = [], []
    league_members: dict[str, list[str]] = defaultdict(list)
    league_meta: dict[str, tuple] = {}

    ordered = sorted(club_league.items(),
                     key=lambda kv: -sum(values.get(p["player_id"], 0.0)
                                         for p in players_by_club[kv[0]]))
    # slugs resolvidos numa passada dedicada — precisamos do mapa cid->slug
    # completo ANTES de emitir jogadores, para resolver empréstimos intra-pack
    # (o clube-mãe do empréstimo pode aparecer mais adiante na ordenação).
    name_by_cid: dict[str, str] = {}
    country_by_cid: dict[str, str] = {}
    for cid, (_, _, row, _country) in ordered:
        tm_name = re.sub(r"\s*\(\d+\)$", "", row["club_name"]).strip()
        slug = slugify(tm_name) or f"clube-{cid}"
        if slug in used_slugs:
            slug = f"{slug}-{cid}"
        used_slugs.add(slug)
        slug_by_cid[cid] = slug
        name_by_cid[cid] = tm_name
        country_by_cid[cid] = ensure_country(row["country_name"])

    real_career_by_pid, real_career_by_name_dob = load_real_career_index(slug_by_cid, name_by_cid)
    matched_by_fallback = 0
    real_team_history_by_slug = load_real_team_history_index(slug_by_cid)
    real_elo_by_cid = load_clubelo_index(slug_by_cid, name_by_cid, country_by_cid, values, players_by_club)

    incomplete_clubs: set[str] = set()  # squad real curto — liga vira inativa
    for rank, (cid, (tier, league_id, row, _country)) in enumerate(ordered):
        tm_name = re.sub(r"\s*\(\d+\)$", "", row["club_name"]).strip()
        slug = slug_by_cid[cid]
        pais_id = ensure_country(row["country_name"])
        league_members[league_id].append(slug)
        league_meta[league_id] = (tier, row["country_name"])

        real_players = players_by_club[cid]
        squad_value = sum(values.get(p["player_id"], 0.0) for p in real_players)
        valued_count = sum(1 for p in real_players if values.get(p["player_id"], 0.0) > 0)
        club_avg_value = squad_value / valued_count if valued_count else 0.0
        # Reputação: Elo real (ClubElo) quando o clube bate; senão estimado
        # por valor de elenco na mesma régua (ver elo_to_reputation) — não é
        # mais rank relativo dentro do nosso banco, é posição numa escala
        # absoluta com âncoras reais.
        club_elo = real_elo_by_cid.get(cid) or estimate_elo_from_value(squad_value)
        rep_hi = elo_to_reputation(club_elo)
        prim, sec = PALETA[hash(slug) % len(PALETA)]

        real_overalls: list[int] = []
        for p in real_players:
            born_ = p.get("date_of_birth") or ""
            age_ = 2026 - int(born_[:4]) if born_[:4].isdigit() else 26
            real_overalls.append(derive_overall(values.get(p["player_id"], 0.0), age_, all_values, club_avg_value))
        club_avg_overall = round(sum(real_overalls) / len(real_overalls)) if real_overalls else GENERIC_OVERALL_HI
        faltam = max(0, SQUAD_TARGET - len(real_players))
        if faltam:
            incomplete_clubs.add(slug)

        # Folha salarial: soma o que o motor VAI pagar a cada jogador gerado
        # (fórmula do próprio motor, sobre o valor de mercado REAL agora —
        # ver marketValue abaixo). Orçamento/reputação: valor REAL de
        # mercado (squad_value, já calculado acima) — não a soma sintética
        # por overall, que deixava o TAMANHO do elenco pesar mais que devia
        # (clube com mais jogadores cadastrados "ficava mais rico" mesmo
        # valendo bem menos de verdade).
        squad_annual_wage = 0.0
        for p, ov in zip(real_players, real_overalls):
            v_ = values.get(p["player_id"], 0.0)
            squad_annual_wage += max(v_ / 200.0, 500.0) if v_ > 0 else engine_annual_wage(ov, 24)
        # genéricos que ainda serão gerados também comem orçamento salarial,
        # na média de overall do próprio clube (é o que eles vão sair com).
        squad_annual_wage += faltam * engine_annual_wage(club_avg_overall, 24)
        wage_budget = max(round(squad_annual_wage * 1.65), 50_000)
        transfer_budget = max(round(squad_value * 0.065), 100_000)
        finance = round(squad_value * 0.35)  # só o "caixa" exibido; não deriva orçamento

        teams.append({
            "id": slug, "name": tm_name,
            "shortName": "".join(w[0] for w in tm_name.split()[:3]).upper() or slug[:3].upper(),
            "city": row["country_name"], "country": pais_id,
            "colors": {"primary": prim, "secondary": sec},
            "reputationRange": [max(0, min(rep_hi - 1, rep_hi - 120)), rep_hi],
            "financeRange": [round(finance * 0.85), round(finance * 1.15) + 1],
            "wageBudgetOverride": wage_budget,
            "transferBudgetOverride": transfer_budget,
            # Elenco incompleto (precisou de genérico pra fechar o time) —
            # o clube joga a liga normalmente (adversário), mas o jogador
            # não pode assumir o comando dele até o dado real ser completado.
            "manageable": faltam == 0,
            "logo": f"assets/logos/{slug}.png",
            "_logo_url": row.get("logo_url", ""),  # removido antes de salvar
            **({"history": real_team_history_by_slug[slug]} if slug in real_team_history_by_slug else {}),
        })

        seen_pids: set[str] = set()
        for p in players_by_club[cid]:
            full = re.sub(r"\s*\(\d+\)$", "", p["player_name"]).strip()
            parts = full.split()
            if not parts:
                continue
            pid = f"{slug}-{slugify(full)}"
            if pid in seen_pids:
                n = 2
                while f"{pid}-{n}" in seen_pids:
                    n += 1
                pid = f"{pid}-{n}"
            seen_pids.add(pid)
            born = p.get("date_of_birth") or ""
            age = 2026 - int(born[:4]) if born[:4].isdigit() else 26
            raw_nat = (p.get("citizenship") or row["country_name"]).strip()
            nat = re.split(r"\s{2,}", raw_nat)[0].strip()  # dupla cidadania: "Albania  Belgium"

            contract_end = p.get("contract_expires") or ""
            loan_parent_slug = slug_by_cid.get(p.get("on_loan_from_club_id") or "")
            real_value = values.get(p["player_id"], 0.0)
            overall = derive_overall(real_value, age, all_values, club_avg_value)
            is_youth = bool(p.get("_youth")) or age <= 18
            height_raw = p.get("height") or ""
            height_cm = None
            try:
                h = float(height_raw)
                if 140 <= h <= 210:
                    height_cm = round(h)
            except ValueError:
                pass
            real_career_entries = real_career_by_pid.get(p["player_id"])
            if real_career_entries is None and born:
                real_career_entries = real_career_by_name_dob.get((norm_person_name(full), born))
                if real_career_entries is not None:
                    matched_by_fallback += 1
            players.append({
                "id": pid, "name": full,
                "firstName": parts[0], "lastName": " ".join(parts[1:]) or parts[0],
                "club": slug, "nationality": ensure_country(nat),
                "position": map_position(p.get("main_position") or p.get("position") or ""),
                "footedness": {"left": "Left", "both": "Both"}.get((p.get("foot") or "").lower(), "Right"),
                **({"dateOfBirth": born} if born else {"age": age}),
                "overall": overall,
                "potential": derive_potential(overall, age, trajectories.get(p["player_id"])),
                **({"heightCm": height_cm} if height_cm else {}),
                **({"marketValue": round(real_value)} if real_value > 0 else {}),
                **({"youth": True} if is_youth and p.get("_youth") else {}),
                **({"contractEnd": contract_end} if re.match(r"^\d{4}-\d{2}-\d{2}$", contract_end) else {}),
                # só marca empréstimo quando o clube-mãe também está no pack —
                # evita referenciar um time que o jogo nunca vai carregar.
                **({"loanFromClub": loan_parent_slug,
                    **({"loanEnd": loan_end} if re.match(r"^\d{4}-\d{2}-\d{2}$", loan_end := p.get("contract_there_expires") or "") else {})}
                   if loan_parent_slug and loan_parent_slug != slug else {}),
                **({"career": real_career_entries} if real_career_entries else {}),
            })

        # Elenco incompleto? Completa com genéricos (sem nome — o motor
        # sorteia um nome real da nacionalidade do clube) até o tamanho
        # mínimo jogável. Overall = média do que o clube TEM de verdade
        # (não um piso fraco universal) — um time incompleto de uma liga
        # forte ainda fica mais forte que um incompleto de liga fraca; dá
        # pra jogar com ele já, e trocar os genéricos no editor conforme
        # mais dado real aparecer.
        for i in range(faltam):
            spread = ((i * 7) % 9) - 4  # -4..+4 em torno da média do clube
            players.append({
                "id": f"{slug}-generico-{i+1}",
                "club": slug, "nationality": pais_id,
                "position": GENERIC_POSITIONS[i % len(GENERIC_POSITIONS)],
                "age": 18 + (i % 15),
                "overall": max(GENERIC_OVERALL_LO, min(90, club_avg_overall + spread)),
            })

    print(f"[ok] histórico real recuperado via fallback nome+nascimento: {matched_by_fallback} jogadores")

    # ── escudos (paralelo) ──
    import subprocess
    logos_dir = OUT / "assets" / "logos"
    logos_dir.mkdir(parents=True, exist_ok=True)

    def fetch(team: dict) -> bool:
        url = team.pop("_logo_url", "")
        dest = logos_dir / f"{team['id']}.png"
        if dest.exists():
            return True
        if not url:
            team.pop("logo", None)
            return False
        r = subprocess.run(["curl", "-sL", "--max-time", "25", "-o", str(dest), url])
        if r.returncode != 0 or not dest.exists() or dest.stat().st_size < 500:
            dest.unlink(missing_ok=True)
            team.pop("logo", None)
            return False
        return True

    with ThreadPoolExecutor(max_workers=12) as ex:
        ok = sum(ex.map(fetch, teams))
    print(f"escudos: {ok}/{len(teams)}")

    # ── cores reais dos clubes jogáveis, extraídas do próprio escudo ──
    # Sem cor real cadastrada por clube (não existe base pra isso), então em
    # vez de tabela manual (inviável pra milhares de clubes) extrai as duas
    # cores dominantes direto da arte real do escudo baixado acima — é dado
    # real do próprio clube, não um palpite. Só clube jogável (manageable):
    # é o que aparece de verdade pro usuário assumir, e é onde a cor importa
    # pro tema da interface. Sem escudo baixado, mantém a cor de balde
    # genérico (PALETA) já atribuída acima.
    playable_recolored = 0
    for team in teams:
        if not team.get("manageable", True):
            continue
        logo_path = logos_dir / f"{team['id']}.png"
        if not logo_path.exists():
            continue
        real_colors = extract_crest_colors(logo_path)
        if real_colors:
            team["colors"] = {"primary": real_colors[0], "secondary": real_colors[1]}
            playable_recolored += 1
    print(f"[ok] cores reais extraídas do escudo: {playable_recolored} clubes jogáveis")

    # ── competições ──
    # Ligas com <8 clubes não validam sozinhas no motor — os clubes não são
    # descartados, viram um balde "sem liga completa" por país (inativo por
    # padrão). Continua crescendo conforme mais dado real aparece; quando
    # cruzar 8, ativa como liga de verdade — é só reprocessar o pack.
    #
    # Pedido explícito: mesmo com elenco/membership imperfeito, China e
    # Arábia Saudita ficam ATIVAS de propósito — muita gente quer jogar com
    # essas ligas específicas, e o time incompleto vira genérico (jogável),
    # não impeditivo.
    FORCE_ACTIVE_COUNTRIES = {"CN", "SA", "MA"}
    FORCE_ACTIVE_LEAGUE_NAME_HINTS = ("chinese super league",)

    # Vagas reais pra Libertadores/Sul-Americana — avaliadas pelo motor a
    # cada fim de temporada (sistema `berths` já existente, não é gerado por
    # aqui: o pack só autoriza a regra, o resultado real da liga decide quem
    # entra a partir do 2º ano de carreira). 1º-4º direto na Libertadores;
    # 6º-11º na Sul-Americana (a vaga do 5º/Pré-Libertadores fica de fora —
    # essa fase eliminatória prévia ainda não existe no motor).
    LEAGUE_BERTHS = {
        "brazil-campeonato-brasileiro-serie-a": [
            {"target": "conmebol-libertadores", "rule": {"kind": "positionRange", "from": 1, "to": 4}},
            {"target": "conmebol-sudamericana", "rule": {"kind": "positionRange", "from": 6, "to": 11}},
        ],
        "argentina-torneo-clausura": [
            {"target": "conmebol-libertadores", "rule": {"kind": "positionRange", "from": 1, "to": 4}},
            {"target": "conmebol-sudamericana", "rule": {"kind": "positionRange", "from": 5, "to": 8}},
        ],
    }
    # Campeão da copa nacional garante vaga direta na Libertadores; se já
    # tiver entrado por posição na liga, a vaga cai pra Sul-Americana
    # (fallbackTo) em vez de sumir.
    CUP_BERTHS = {
        "bra-copa-do-brasil": [
            {"target": "conmebol-libertadores", "rule": {"kind": "cupWinner"},
             "fallbackTo": "conmebol-sudamericana"},
        ],
    }

    inactive_pool: dict[str, list[str]] = defaultdict(list)  # país -> slugs
    global_pool: list[str] = []
    comps = []
    inactive_league_ids: set[str] = set()
    for league_id, members in league_members.items():
        tier, country_name = league_meta[league_id]
        country_cid = PAISES_LIGA[country_name][0] if country_name in PAISES_LIGA else country_id(country_name)
        # tamanho ATUAL (pós-fusão de satélites de base), não o registrado em
        # build_real_leagues — uma competição "U21" pode perder membros pra
        # fusão de academia e cair abaixo do mínimo depois de já ter passado
        # no primeiro corte.
        #
        # Órfãos (league_id "orfaos-*") nunca viram liga de verdade, mesmo
        # com 8+ membros — não têm membership real confirmada, só clube +
        # país inferido pela nacionalidade do elenco. Sempre vão pro balde
        # "sem liga completa" do país, que já tem tratamento próprio (nome
        # real quando existe, senão inativo).
        if len(members) < 8 or league_id.startswith("orfaos-"):
            inactive_pool[country_cid].extend(members)
            continue
        comps.append({
            "id": league_id, "name": league_names.get(league_id) or league_id,
            "type": "League", "scope": "Domestic",
            "countryId": country_cid,
            "priority": 10 - tier,
            "format": {"kind": "LeagueTable", "legs": 2},
            "participants": {"explicit": members},
            **({"berths": LEAGUE_BERTHS[league_id]} if league_id in LEAGUE_BERTHS else {}),
        })
        # Ativação depende só de TER os clubes certos (8+, já garantido
        # acima) — não da profundidade do elenco de cada um. Agora que todo
        # clube no pack tem base real (mesmo que 1 jogador), elenco raso é a
        # norma, não motivo pra desligar a liga inteira; o clube incompleto
        # já fica marcado (incomplete_clubs) pra quem quiser editar.

    for country_cid, slugs in inactive_pool.items():
        if len(slugs) >= 8:
            lid = f"sem-liga-completa-{country_cid.lower()}"
            NOME_FORCADO = {
                "SA": "Saudi Pro League",
                "MA": "Botola Pro",
            }
            nome_real = NOME_FORCADO.get(country_cid)
            comps.append({
                "id": lid,
                "name": nome_real or f"Clubes sem liga completa — {country_cid}",
                "type": "League", "scope": "Domestic", "countryId": country_cid,
                "priority": 4 if nome_real else 0,
                "format": {"kind": "LeagueTable", "legs": 2},
                "participants": {"explicit": slugs},
            })
            if not nome_real:
                inactive_league_ids.add(lid)
        else:
            global_pool.extend(slugs)
    if len(global_pool) >= 8:
        comps.append({
            "id": "sem-liga-completa-mundo", "name": "Clubes sem liga completa — Resto do Mundo",
            "type": "League", "scope": "International",
            "priority": 0, "format": {"kind": "LeagueTable", "legs": 2},
            "participants": {"explicit": global_pool},
        })
        inactive_league_ids.add("sem-liga-completa-mundo")
    elif global_pool:
        print(f"[!] {len(global_pool)} clubes descartados — nem o balde global chegou a 8 "
              f"(sem liga viável ainda): {global_pool[:10]}")

    # ── copas domésticas + continentais ─────────────────────────────────────
    # Participantes: até CUP_FIELD_SIZE clubes REAIS do país, cruzando TODAS
    # as divisões (não só a elite ativa) — dá o confronto "zebra" de verdade
    # (ex.: Nova Iguaçu, Série D, pegando o Flamengo na Copa do Brasil) sem
    # cair no bug antigo do seletor "todo mundo do país" (que reintroduzia
    # milhares de clubes e estourava a memória — ver histórico do pack).
    # `teams` já vem ordenado por valor de elenco (ordered), então o corte
    # nos N primeiros do país já favorece quem realmente tem chance na copa.
    # Só clube com membership de liga REAL confirmada entra no campo da copa
    # — órfão (recuperado só por nacionalidade majoritária do elenco) pode
    # ter país errado (ex.: clube tailandês com muitos brasileiros expatriados
    # acaba rotulado "BR" pela heurística; sem essa exclusão ele colava na
    # Copa do Brasil junto com o Flamengo).
    real_club_slugs: set[str] = {
        slug
        for league_id, members in league_members.items()
        if not league_id.startswith("orfaos-")
        for slug in members
    }
    CUP_FIELD_SIZE = 64
    teams_by_country: dict[str, list[str]] = defaultdict(list)
    for t in teams:
        if t["id"] in real_club_slugs:
            teams_by_country[t["country"]].append(t["id"])

    COPAS = [("eng-fa-cup", "FA Cup", "ENG"), ("esp-copa-del-rey", "Copa del Rey", "ES"),
             ("ita-coppa-italia", "Coppa Italia", "IT"), ("ger-dfb-pokal", "DFB-Pokal", "DE"),
             ("fra-coupe-de-france", "Coupe de France", "FR"),
             ("bra-copa-do-brasil", "Copa do Brasil", "BR"),
             ("por-taca", "Taça de Portugal", "PT"), ("ned-knvb-beker", "KNVB Beker", "NL")]
    for cup_id, cup_nome, pais in COPAS:
        campo = teams_by_country.get(pais, [])[:CUP_FIELD_SIZE]
        if len(campo) < 8:
            continue
        comps.append({
            "id": cup_id, "name": cup_nome, "type": "Cup", "scope": "Domestic",
            "countryId": pais, "priority": 5,
            "format": {"kind": "Knockout"},
            "participants": {"explicit": campo},
            **({"berths": CUP_BERTHS[cup_id]} if cup_id in CUP_BERTHS else {}),
        })

    conf_by_cid = {c["id"]: c["confederation"] for c in countries.values()}
    # teams já está ordenado por valor de elenco (decrescente). Só clubes com
    # filiação de liga real confirmada (mesmo filtro do balde de copas
    # nacionais acima) — evita clube órfão mal-rotulado por nacionalidade do
    # elenco (ex.: clube tailandês com maioria de jogadores brasileiros)
    # entrar numa continental da confederação errada.
    clubs_by_confed: dict[str, list[str]] = defaultdict(list)
    for t in teams:
        if t["id"] in real_club_slugs:
            clubs_by_confed[conf_by_cid.get(t["country"], "")].append(t["id"])
    uefa_clubs = clubs_by_confed["uefa"]
    conmebol_clubs = clubs_by_confed["conmebol"]
    afc_clubs = clubs_by_confed["afc"]
    concacaf_clubs = clubs_by_confed["concacaf"]
    # CAF/OFC: quase nenhum clube tem filiação de liga confirmada na nossa
    # fonte (a maioria entrou como "órfão", país inferido só pela
    # nacionalidade majoritária do elenco) — sem esse relaxamento essas duas
    # confederações ficariam sem continental nenhuma. Aceito o risco residual
    # de país errado aqui (pedido explícito), mas mantendo os outros baldes
    # (UEFA/CONMEBOL/AFC/Concacaf) restritos a clube com liga real confirmada.
    all_clubs_by_confed: dict[str, list[str]] = defaultdict(list)
    for t in teams:
        all_clubs_by_confed[conf_by_cid.get(t["country"], "")].append(t["id"])
    caf_clubs = all_clubs_by_confed["caf"]
    ofc_clubs = all_clubs_by_confed["ofc"]
    CONTINENTAIS = [
        ("uefa-champions-league", "Champions League", uefa_clubs[:32], 7,
         "GroupAndKnockout"),
        ("uefa-europa-league", "Europa League", uefa_clubs[32:64], 6,
         "GroupAndKnockout"),
        ("conmebol-libertadores", "Copa Libertadores", conmebol_clubs[:16], 7,
         "GroupAndKnockout"),
        ("conmebol-sudamericana", "Copa Sul-Americana", conmebol_clubs[16:32], 6,
         "GroupAndKnockout"),
        ("afc-champions-league-elite", "AFC Champions League Elite",
         afc_clubs[:32], 6, "GroupAndKnockout"),
        ("caf-champions-league", "CAF Champions League", caf_clubs[:32], 6,
         "GroupAndKnockout"),
        ("concacaf-champions-cup", "Concacaf Champions Cup",
         concacaf_clubs[:16], 6, "GroupAndKnockout"),
        # OFC tem clube demais pra formar liga própria mas de menos pra grupos
        # (11 no total, ver contagem de países) — chaveamento direto, como as
        # copas nacionais de balde pequeno.
        ("ofc-champions-league", "OFC Champions League", ofc_clubs[:8], 5,
         "Knockout"),
    ]
    for cont_id, cont_nome, membros, prio, formato in CONTINENTAIS:
        if len(membros) >= 8:
            format_def = (
                {"kind": "GroupAndKnockout", "legs": 2, "groupSize": 4,
                 "qualifiersPerGroup": 2}
                if formato == "GroupAndKnockout" else {"kind": "Knockout"}
            )
            comps.append({
                "id": cont_id, "name": cont_nome, "type": "ContinentalClub",
                "scope": "Continental", "priority": prio,
                "format": format_def,
                "participants": {"explicit": membros},
            })

    (OUT / "countries" / "paises.json").write_text(json.dumps(
        {"schema": "country", "items": sorted(countries.values(), key=lambda c: c["id"])},
        ensure_ascii=False, indent=1), encoding="utf-8")
    (OUT / "teams" / "mundo.json").write_text(json.dumps(
        {"schema": "team", "items": teams}, ensure_ascii=False, indent=1), encoding="utf-8")
    (OUT / "players" / "mundo.json").write_text(json.dumps(
        {"schema": "player", "items": players}, ensure_ascii=False, indent=1), encoding="utf-8")
    (OUT / "competitions" / "ligas.json").write_text(json.dumps(
        {"schema": "competition", "items": comps}, ensure_ascii=False, indent=2), encoding="utf-8")

    # Só as ligas prioritárias do pedido ficam ativas por padrão — o resto
    # do mundo (150+ competições) continua no pacote, presente e jogável
    # contra, só não pré-marcado pra simular logo de cara. Índia e Egito não
    # têm dado suficiente pra formar liga própria (ver prints acima) — ficam
    # de fora até aparecer fonte nova. Marrocos (Botola Pro) tem liga própria
    # mas fica de fora do ativo por padrão por pedido explícito — membership
    # incompleta demais pra já entrar jogável; só a Arábia Saudita, mesmo
    # incompleta, entra ativa.
    PAISES_PRIORITARIOS = {
        "ENG", "ES", "DE", "IT", "US", "BR", "MX", "FR",
        "SA", "AR", "TR", "NL", "PT",
        "JP", "KR", "CN", "SCO",
    }
    # Só a elite (1ª divisão) + copa nacional de cada país prioritário entra
    # ativa por padrão — divisões de base (Série B/C/D, Championship, League
    # One/Two etc.) ficam no pacote/editor, ativáveis quando o elenco delas
    # completar. Motivo: a carreira carrega o elenco INTEIRO de toda liga
    # ativa de uma vez (sem lazy-loading ainda) — com a pirâmide completa dos
    # 20 países isso passava de 140 mil jogadores e ~450MB por partida,
    # estourando a memória do WebView bem na hora de abrir a carreira.
    active_comp_ids = [
        c["id"] for c in comps
        if c["id"] not in inactive_league_ids and c.get("countryId") in PAISES_PRIORITARIOS
        and (c["type"] == "Cup" or (c["type"] == "League" and c["priority"] in (9, 4)))
    ]
    # Continentais entram ativas também — sem isso a vaga de Libertadores/
    # Sul-Americana configurada acima (LEAGUE_BERTHS/CUP_BERTHS) não tem
    # onde aterrissar: a competição-alvo nunca carregava na carreira.
    active_comp_ids += [c["id"] for c in comps if c["type"] == "ContinentalClub"]
    (OUT / "package.json").write_text(json.dumps({
        "schema": "world", "id": "mundo-real", "name": "Mundo Real",
        "description": "Base única do jogo: todos os clubes e jogadores conhecidos "
                        "(openfootball + transfermarkt/salimt). Ligas/clubes com elenco "
                        "ou membership incompletos entram desativados — ative manualmente "
                        "quando completar o dado, ou edite os genéricos no editor. "
                        "Uso comunitário, não-comercial.",
        "version": "2.0.0", "author": "Leonardo", "license": "CC-BY-4.0",
        "packageType": "database", "formatVersion": 1, "baseYear": 2026,
        "defaultActiveCompetitions": active_comp_ids,
    }, ensure_ascii=False, indent=2), encoding="utf-8")

    ovs = [p["overall"] for p in players]
    print(f"[ok] {len(comps)} competições ({len(comps) - len(inactive_league_ids)} ativas, "
          f"{len(inactive_league_ids)} inativas), {len(teams)} clubes "
          f"({len(incomplete_clubs)} com elenco incompleto), {len(players)} jogadores, "
          f"{len(countries)} países → {OUT}")
    print(f"overall: min {min(ovs)} · média {sum(ovs)//len(ovs)} · max {max(ovs)}")
    for p in sorted(players, key=lambda p: -p["overall"])[:10]:
        print(f"  {p['overall']}  {p['name']}  ({p['club']})")


if __name__ == "__main__":
    main()
