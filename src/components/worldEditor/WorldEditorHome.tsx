import { useState, useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowLeft,
  Package,
  FolderOpen,
  Clock,
  ChevronRight,
  Package2,
} from "lucide-react";
import type { WorldMetaDef } from "../menu/PackageEditor/types";
import type { SamplePackage } from "../menu/PackageEditor/sampleData";
import type { PackageInfo } from "../menu/WorldSelect";

export interface RecentProject {
  path: string;
  name: string;
  openedAt: string;
}

interface WorldEditorHomeProps {
  isBusy: boolean;
  errorMsg: string | null;
  recentProjects: RecentProject[];
  onNewPackage: (meta: WorldMetaDef, sample: SamplePackage | null) => void;
  onOpenPackage: () => void;
  onOpenRecent: (path: string) => void;
}

// O jogo tem uma única base real (o pacote "mundo-real" instalado — 11391
// clubes / 233921 jogadores / 168 competições). Esta tela não oferece criar
// um mundo do zero nem exemplos: edita-se essa base direto ("Abrir Mundo"
// fica só como escape hatch pra abrir manualmente um outro pacote/pasta).
export function WorldEditorHome({
  isBusy,
  errorMsg,
  recentProjects,
  onOpenPackage,
  onOpenRecent,
}: WorldEditorHomeProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();

  const [installedPackages, setInstalledPackages] = useState<PackageInfo[]>([]);

  useEffect(() => {
    invoke<PackageInfo[]>("list_installed_packages")
      .then(setInstalledPackages)
      .catch(() => {});
  }, []);

  const topBar = (
    <div className="flex-shrink-0 h-12 flex items-center px-4 border-b border-gray-200 dark:border-navy-700 bg-white dark:bg-navy-800">
      <button
        onClick={() => navigate("/")}
        className="flex items-center gap-1.5 text-sm text-gray-500 dark:text-gray-400 hover:text-gray-900 dark:hover:text-white transition-colors"
      >
        <ArrowLeft className="w-4 h-4" />
        {t("menu.mainMenu")}
      </button>
    </div>
  );

  return (
    <div className="min-h-screen flex flex-col bg-gray-50 dark:bg-navy-900">
      {topBar}

      <div className="flex-1 overflow-y-auto">
        <div className="max-w-lg mx-auto px-6 py-10 flex flex-col gap-8">
          {/* Hero */}
          <div className="text-center">
            <Package className="w-12 h-12 text-primary-500 mx-auto mb-3" />
            <h1 className="text-2xl font-heading font-bold uppercase tracking-wide text-gray-900 dark:text-white">
              {t("worldEditor.title")}
            </h1>
            <p className="text-sm text-gray-500 dark:text-gray-400 mt-1">
              {t("worldEditor.homeSubtitle")}
            </p>
          </div>

          {errorMsg && (
            <div className="text-sm text-red-600 dark:text-red-400 bg-red-50 dark:bg-red-500/10 border border-red-200 dark:border-red-500/30 rounded-xl px-4 py-3">
              {errorMsg}
            </div>
          )}

          {/* Installed packages — a base real do jogo vive aqui */}
          {installedPackages.length > 0 && (
            <div>
              <h3 className="flex items-center gap-2 text-xs font-semibold text-gray-400 dark:text-gray-500 uppercase tracking-wide mb-2">
                <Package2 className="w-3.5 h-3.5" />
                {t("worldSelect.installedPackages")}
              </h3>
              <div className="flex flex-col gap-1">
                {installedPackages.map((pkg) => (
                  <div
                    key={pkg.id}
                    className="flex items-center gap-3 px-4 py-3 bg-white dark:bg-navy-800 rounded-xl border border-gray-100 dark:border-navy-700"
                  >
                    <Package2 className="w-4 h-4 text-gray-400 dark:text-gray-500 flex-shrink-0" />
                    <div className="flex-1 min-w-0">
                      <p className="text-sm font-medium text-gray-800 dark:text-gray-200 truncate">
                        {pkg.name}
                      </p>
                      <p className="text-xs text-gray-400 dark:text-gray-500">
                        v{pkg.version}
                        {pkg.author ? ` · ${pkg.author}` : ""}
                        {" · "}
                        {pkg.teamCount} teams
                      </p>
                    </div>
                    <button
                      onClick={() => onOpenRecent(pkg.installedPath)}
                      disabled={isBusy}
                      className="text-xs font-semibold text-primary-500 hover:text-primary-700 dark:hover:text-primary-300 transition-colors disabled:opacity-60 flex-shrink-0"
                    >
                      {t("worldEditor.openInEditor")}
                    </button>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Recent projects */}
          {recentProjects.length > 0 && (
            <div>
              <h3 className="flex items-center gap-2 text-xs font-semibold text-gray-400 dark:text-gray-500 uppercase tracking-wide mb-2">
                <Clock className="w-3.5 h-3.5" />
                {t("worldEditor.recentProjects")}
              </h3>
              <div className="flex flex-col gap-1">
                {recentProjects.map((proj) => (
                  <button
                    key={proj.path}
                    onClick={() => onOpenRecent(proj.path)}
                    disabled={isBusy}
                    className="flex items-center gap-3 w-full px-4 py-3 bg-white dark:bg-navy-800 hover:bg-gray-50 dark:hover:bg-navy-700 rounded-xl border border-gray-100 dark:border-navy-700 transition-colors text-left disabled:opacity-60"
                  >
                    <Package2 className="w-4 h-4 text-gray-400 dark:text-gray-500 flex-shrink-0" />
                    <div className="flex-1 min-w-0">
                      <p className="text-sm font-medium text-gray-800 dark:text-gray-200 truncate">
                        {proj.name}
                      </p>
                      <p className="text-xs text-gray-400 dark:text-gray-500 truncate font-mono">
                        {proj.path}
                      </p>
                    </div>
                    <ChevronRight className="w-4 h-4 text-gray-300 dark:text-gray-600 flex-shrink-0" />
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* Escape hatch avançado: abrir manualmente outro pacote/pasta */}
          <button
            onClick={onOpenPackage}
            disabled={isBusy}
            className="flex items-center gap-4 w-full p-5 bg-white dark:bg-navy-800 hover:bg-gray-50 dark:hover:bg-navy-700 text-gray-800 dark:text-gray-200 rounded-2xl transition-all duration-200 border border-gray-200 dark:border-navy-600 hover:border-accent-400 dark:hover:border-accent-400 shadow-sm disabled:opacity-60 disabled:cursor-not-allowed"
          >
            <FolderOpen className="w-7 h-7 text-accent-500 dark:text-accent-400 flex-shrink-0" />
            <div className="text-left">
              <p className="font-heading font-bold text-lg uppercase tracking-wide">
                {t("worldEditor.openPackage")}
              </p>
              <p className="text-sm text-gray-400 dark:text-gray-500 mt-0.5">
                {t("worldEditor.openPackageDesc")}
              </p>
            </div>
          </button>
        </div>
      </div>
    </div>
  );
}
