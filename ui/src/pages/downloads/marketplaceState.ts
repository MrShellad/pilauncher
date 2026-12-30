import { cleanup, signal } from "nsh";
import {
  marketBridge,
  versionsBridge,
  type InstanceDto,
  type MarketCategoryDto,
  type MarketProjectDetailDto,
  type MarketProjectSummaryDto,
  type MarketSearchResultDto,
  type VersionCatalogDto,
} from "../../bridge";
import { t } from "../../i18n";
import {
  emptyInstalledIndex,
  loadInstalledIndexForInstance,
  loaderOptionForInstance,
  matchesInstalledIndex,
  type InstalledInstanceIndex,
} from "./instanceInstalledMatcher";
import {
  allCategoriesLabel,
  localizeCategoryLabel,
  type MarketContentKind,
} from "./marketplaceData";

export type MarketSortOption =
  | "downloads"
  | "updated"
  | "follows"
  | "relevance";

export type MarketLoaderOption =
  | "all"
  | "fabric"
  | "neoforge"
  | "forge"
  | "quilt";

export const ALL_VERSIONS_VALUE = "all";

export const MARKET_SORT_SELECT_OPTIONS: readonly MarketSortOption[] = [
  "downloads",
  "updated",
  "follows",
  "relevance",
];

export const MARKET_LOADER_SELECT_OPTIONS: readonly MarketLoaderOption[] = [
  "all",
  "fabric",
  "neoforge",
  "forge",
  "quilt",
];

export function marketSortLabel(sort: MarketSortOption): string {
  return t(`market.sort.${sort}`);
}

export function marketSortFromLabel(label: string): MarketSortOption {
  return (
    MARKET_SORT_SELECT_OPTIONS.find((opt) => marketSortLabel(opt) === label) ??
    "downloads"
  );
}

export function marketLoaderLabel(loader: MarketLoaderOption): string {
  switch (loader) {
    case "fabric":
      return "Fabric";
    case "neoforge":
      return "NeoForge";
    case "forge":
      return "Forge";
    case "quilt":
      return "Quilt";
    case "all":
    default:
      return t("market.loader.all");
  }
}

export function marketLoaderFromLabel(label: string): MarketLoaderOption {
  return (
    MARKET_LOADER_SELECT_OPTIONS.find(
      (opt) => marketLoaderLabel(opt) === label,
    ) ?? "all"
  );
}

const FALLBACK_RELEASE_VERSIONS: readonly string[] = [
  "1.21.4",
  "1.21.1",
  "1.20.4",
  "1.20.1",
  "1.19.4",
  "1.19.2",
  "1.18.2",
  "1.16.5",
];

const PAGE_SIZE = 20;
const SEARCH_CACHE_TTL_MS = 120_000;
const MAX_SEARCH_CACHE_ENTRIES = 32;

interface CachedSearchEntry {
  hits: MarketProjectSummaryDto[];
  totalHits: number;
  fetchedAt: number;
}

function buildSearchCacheKey(params: {
  provider: string;
  kind: MarketContentKind;
  loader: string | undefined;
  gameVersion: string | undefined;
  category: string | undefined;
  sort: string;
  query: string;
}): string {
  return [
    params.provider,
    params.kind,
    params.loader ?? "",
    params.gameVersion ?? "",
    params.category ?? "",
    params.sort,
    params.query,
  ].join("|");
}

function extractReleaseVersions(catalog: VersionCatalogDto | null): string[] {
  if (!catalog) return [...FALLBACK_RELEASE_VERSIONS];
  const seen = new Set<string>();
  const out: string[] = [];
  for (const group of catalog.groups) {
    for (const ver of group.versions) {
      if (ver.channel === "release" && !seen.has(ver.id)) {
        seen.add(ver.id);
        out.push(ver.id);
      }
    }
  }
  if (out.length === 0) {
    return [...FALLBACK_RELEASE_VERSIONS];
  }
  return out;
}

function safeCachedCatalog(): VersionCatalogDto | null {
  try {
    return versionsBridge.cachedCatalog();
  } catch {
    return null;
  }
}

function mapSortToApi(sort: MarketSortOption): string {
  return sort;
}

function mapLoaderToApi(loader: MarketLoaderOption): string | undefined {
  return loader === "all" ? undefined : loader;
}

export interface DynamicCategorySelectItem {
  /** Provider-native ID sent on search (`null` = all categories). */
  providerId: string | null;
  /** Platform-agnostic canonical category key used for icon & localization lookup (`null` = all). */
  canonicalKey: string | null;
  /** Localized display label shown inside `Select` trigger & `MenuItem`. */
  label: string;
}

export interface MarketplaceStore {
  targetInstance: InstanceDto | undefined;
  availableProviders: () => string[];
  providerId: () => string;
  setProviderId: (provider: string) => void;
  activeCategory: () => MarketContentKind;
  setActiveCategory: (kind: MarketContentKind) => void;
  loaderFilter: () => MarketLoaderOption;
  setLoaderFilter: (loader: MarketLoaderOption) => void;
  versionFilter: () => string;
  setVersionFilter: (version: string) => void;
  selectedVersionLabel: () => string;
  selectVersionByLabel: (label: string) => void;
  releaseVersionOptions: () => string[];
  dynamicCategories: () => MarketCategoryDto[];
  categorySelectOptions: () => DynamicCategorySelectItem[];
  selectedCategoryLabel: () => string;
  selectCategoryByLabel: (label: string) => void;
  sortBy: () => MarketSortOption;
  setSortBy: (sort: MarketSortOption) => void;
  searchQuery: () => string;
  setSearchQuery: (query: string) => void;
  submitSearch: () => void;
  resetFilters: () => void;
  refreshList: () => void;
  loadMore: () => void;
  items: () => MarketProjectSummaryDto[];
  totalHits: () => number;
  loadingList: () => boolean;
  loadingMore: () => boolean;
  hasMore: () => boolean;
  listError: () => string | null;
  listScrollY: () => number;
  listScrollSeq: () => number;
  recordListScrollY: (offsetY: number) => void;
  focusedProjectId: () => string | null;
  setFocusedProjectId: (id: string | null) => void;
  detailSummary: () => MarketProjectSummaryDto | null;
  detailData: () => MarketProjectDetailDto | null;
  detailLoading: () => boolean;
  detailError: () => string | null;
  openDetail: (summary: MarketProjectSummaryDto) => void;
  retryDetail: () => void;
  closeDetail: () => void;
  searchDialogOpen: () => boolean;
  setSearchDialogOpen: (open: boolean) => void;
  installDrawerOpen: () => boolean;
  installVersionId: () => string | null;
  installPreferredGameVersion: () => string | null;
  openInstallDrawer: (
    versionId?: string | null,
    preferredGameVersion?: string | null,
  ) => void;
  closeInstallDrawer: () => void;
  installingProjectId: () => string | null;
  installedCount: () => number;
  isProjectInstalled: (item: MarketProjectSummaryDto) => boolean;
  quickInstallToTarget: (
    item: MarketProjectSummaryDto,
    versionId?: string | null,
    preferredGameVersion?: string | null,
  ) => void;
  installForInstance: (
    projectId: string,
    inst: InstanceDto,
    versionId?: string | null,
    preferredGameVersion?: string | null,
  ) => Promise<void>;
  toastMessage: () => string | null;
  toastTone: () => "success" | "danger" | "info";
  dismissToast: () => void;
}

function safeRegisteredProviders(): string[] {
  try {
    const list = marketBridge.providers();
    if (Array.isArray(list) && list.length > 0) {
      return list;
    }
  } catch {
    // Fallback to default Modrinth when bridge is unavailable.
  }
  return ["modrinth"];
}

export function createMarketplaceStore(options: {
  locale: () => string;
  initialCategory?: MarketContentKind;
  targetInstance?: InstanceDto;
  onDownloadStarted?: () => void;
}): MarketplaceStore {
  const targetInst = options.targetInstance;
  const initialKind: MarketContentKind = options.initialCategory ?? "mod";
  const registeredProviders = safeRegisteredProviders();
  const availableProviders = signal<string[]>(registeredProviders);
  const providerId = signal<string>(registeredProviders[0] ?? "modrinth");
  const activeCategory = signal<MarketContentKind>(initialKind);
  const loaderFilter = signal<MarketLoaderOption>(
    targetInst ? loaderOptionForInstance(targetInst, initialKind) : "all",
  );
  const versionFilter = signal<string>(
    targetInst?.gameVersion?.trim() ? targetInst.gameVersion : ALL_VERSIONS_VALUE,
  );
  const rawReleaseVersions = signal<string[]>(
    extractReleaseVersions(safeCachedCatalog()),
  );
  const dynamicCategories = signal<MarketCategoryDto[]>([]);
  const selectedCategoryProviderId = signal<string | null>(null);
  const sortBy = signal<MarketSortOption>("downloads");
  const searchQuery = signal<string>("");

  const items = signal<MarketProjectSummaryDto[]>([]);
  const totalHits = signal<number>(0);
  const loadingList = signal<boolean>(true);
  const loadingMore = signal<boolean>(false);
  const listError = signal<string | null>(null);

  const focusedProjectId = signal<string | null>(null);
  const listScrollY = signal<number>(0);
  const listScrollSeq = signal<number>(0);
  let lastListScrollY = 0;

  const recordListScrollY = (offsetY: number) => {
    lastListScrollY = Number.isFinite(offsetY) ? Math.max(0, offsetY) : 0;
  };

  const resetListScroll = () => {
    lastListScrollY = 0;
    listScrollY.set(0);
    listScrollSeq.set(listScrollSeq() + 1);
  };
  const detailSummary = signal<MarketProjectSummaryDto | null>(null);
  const detailData = signal<MarketProjectDetailDto | null>(null);
  const detailLoading = signal<boolean>(false);
  const detailError = signal<string | null>(null);

  const searchDialogOpen = signal<boolean>(false);
  const installDrawerOpen = signal<boolean>(false);
  const installVersionId = signal<string | null>(null);
  const installPreferredGameVersion = signal<string | null>(null);
  const installingProjectId = signal<string | null>(null);
  const installedIndex = signal<InstalledInstanceIndex>(emptyInstalledIndex());

  const toastMessage = signal<string | null>(null);
  const toastTone = signal<"success" | "danger" | "info">("success");

  let searchSeq = 0;
  let detailSeq = 0;
  let categorySeq = 0;
  let toastSeq = 0;
  let disposed = false;
  let prefetchedSiblings = false;
  let prefetchTimer: ReturnType<typeof setTimeout> | null = null;

  const searchCache = new Map<string, CachedSearchEntry>();
  const inflightSearch = new Map<string, Promise<MarketSearchResultDto>>();
  const categoriesCache = new Map<string, MarketCategoryDto[]>();
  const inflightCategories = new Map<string, Promise<MarketCategoryDto[]>>();

  cleanup(() => {
    disposed = true;
    if (prefetchTimer !== null) {
      clearTimeout(prefetchTimer);
      prefetchTimer = null;
    }
  });

  const putSearchCache = (
    key: string,
    hits: MarketProjectSummaryDto[],
    hitsTotal: number,
  ) => {
    if (searchCache.has(key)) {
      searchCache.delete(key);
    }
    searchCache.set(key, { hits, totalHits: hitsTotal, fetchedAt: Date.now() });
    if (searchCache.size > MAX_SEARCH_CACHE_ENTRIES) {
      const oldestKey = searchCache.keys().next().value;
      if (oldestKey !== undefined) {
        searchCache.delete(oldestKey);
      }
    }
  };

  const getFreshSearchCache = (key: string): CachedSearchEntry | null => {
    const entry = searchCache.get(key);
    if (!entry) return null;
    if (Date.now() - entry.fetchedAt > SEARCH_CACHE_TTL_MS) {
      searchCache.delete(key);
      return null;
    }
    return entry;
  };

  const requestCategories = (
    kind: MarketContentKind,
    provider: string,
  ): Promise<MarketCategoryDto[]> => {
    const key = `${provider}:${kind}`;
    const existing = inflightCategories.get(key);
    if (existing) return existing;
    const promise = marketBridge.categories(kind, provider, false)
      .then((list) => {
        categoriesCache.set(key, list);
        return list;
      })
      .finally(() => {
        if (inflightCategories.get(key) === promise) {
          inflightCategories.delete(key);
        }
      });
    inflightCategories.set(key, promise);
    return promise;
  };

  const requestSearchPage = (
    cacheKey: string,
    req: {
      provider: string;
      query: string | undefined;
      kind: MarketContentKind;
      loader: string | undefined;
      gameVersion: string | undefined;
      category: string | undefined;
      sort: string;
      offset: number;
      limit: number;
    },
    useDedupe: boolean,
  ): Promise<MarketSearchResultDto> => {
    if (useDedupe) {
      const existing = inflightSearch.get(cacheKey);
      if (existing) return existing;
    }
    const promise = marketBridge.search(req)
      .then((res) => {
        if (req.offset === 0) {
          putSearchCache(cacheKey, res.hits, res.totalHits);
        }
        return res;
      })
      .finally(() => {
        if (useDedupe && inflightSearch.get(cacheKey) === promise) {
          inflightSearch.delete(cacheKey);
        }
      });
    if (useDedupe) {
      inflightSearch.set(cacheKey, promise);
    }
    return promise;
  };

  const scheduleSiblingPrefetch = () => {
    if (disposed || prefetchedSiblings || targetInst || initialKind === "modpack") {
      return;
    }
    prefetchedSiblings = true;
    prefetchTimer = setTimeout(() => {
      prefetchTimer = null;
      if (disposed) return;
      const provider = providerId();
      const siblings: readonly MarketContentKind[] = ["mod", "shader", "resourcepack"];
      for (const kind of siblings) {
        if (kind === activeCategory()) continue;
        const catKey = `${provider}:${kind}`;
        if (!categoriesCache.has(catKey)) {
          void requestCategories(kind, provider).catch(() => {});
        }
        const key = buildSearchCacheKey({
          provider,
          kind,
          loader: undefined,
          gameVersion: undefined,
          category: undefined,
          sort: "downloads",
          query: "",
        });
        if (!getFreshSearchCache(key)) {
          void requestSearchPage(
            key,
            {
              provider,
              query: undefined,
              kind,
              loader: undefined,
              gameVersion: undefined,
              category: undefined,
              sort: "downloads",
              offset: 0,
              limit: PAGE_SIZE,
            },
            true,
          ).catch(() => {});
        }
      }
    }, 80);
  };

  const showToast = (
    tone: "success" | "danger" | "info",
    message: string,
    autoDismissMs = 4500,
  ) => {
    const seq = ++toastSeq;
    toastTone.set(tone);
    toastMessage.set(message);
    if (autoDismissMs > 0) {
      setTimeout(() => {
        if (toastSeq === seq) {
          toastMessage.set(null);
        }
      }, autoDismissMs);
    }
  };

  const refreshInstalledForTarget = () => {
    if (!targetInst) return;
    void loadInstalledIndexForInstance(targetInst, activeCategory())
      .then((index) => {
        installedIndex.set(index);
      })
      .catch(() => {
        // Ignore transient SQLite/FS read error.
      });
  };

  const fetchCategories = (kind: MarketContentKind, provider: string) => {
    const seq = ++categorySeq;
    const cached = categoriesCache.get(`${provider}:${kind}`);
    if (cached) {
      dynamicCategories.set(cached);
      return;
    }
    void requestCategories(kind, provider)
      .then((list) => {
        if (disposed || seq !== categorySeq) return;
        dynamicCategories.set(list);
      })
      .catch(() => {
        if (disposed || seq !== categorySeq) return;
      });
  };

  const fetchSearch = (append: boolean, forceRefresh = false) => {
    const seq = ++searchSeq;
    const provider = providerId();
    const kind = activeCategory();
    const q = searchQuery().trim();
    const loader = mapLoaderToApi(loaderFilter());
    const ver = versionFilter();
    const gameVersion = ver !== ALL_VERSIONS_VALUE ? ver : undefined;
    const category = selectedCategoryProviderId() ?? undefined;
    const sort = mapSortToApi(sortBy());
    const cacheKey = buildSearchCacheKey({
      provider,
      kind,
      loader,
      gameVersion,
      category,
      sort,
      query: q,
    });

    if (!append && !forceRefresh) {
      const cached = getFreshSearchCache(cacheKey);
      if (cached) {
        totalHits.set(cached.totalHits);
        items.set(cached.hits);
        if (cached.hits.length > 0) {
          focusedProjectId.set(cached.hits[0]!.id);
        }
        listError.set(null);
        loadingList.set(false);
        loadingMore.set(false);
        scheduleSiblingPrefetch();
        return;
      }
    }

    const offset = append ? items().length : 0;
    if (append) {
      loadingMore.set(true);
    } else {
      loadingList.set(true);
      listError.set(null);
    }

    void requestSearchPage(
      cacheKey,
      {
        provider,
        query: q.length > 0 ? q : undefined,
        kind,
        loader,
        gameVersion,
        category,
        sort,
        offset,
        limit: PAGE_SIZE,
      },
      !append && !forceRefresh,
    )
      .then((res) => {
        if (disposed || seq !== searchSeq) return;
        totalHits.set(res.totalHits);
        if (append) {
          const existingIds = new Set(items().map((p) => p.id));
          const merged = [
            ...items(),
            ...res.hits.filter((h) => !existingIds.has(h.id)),
          ];
          items.set(merged);
          putSearchCache(cacheKey, merged, res.totalHits);
        } else {
          items.set(res.hits);
          if (res.hits.length > 0) {
            focusedProjectId.set(res.hits[0]!.id);
          }
          scheduleSiblingPrefetch();
        }
        listError.set(null);
      })
      .catch((err) => {
        if (disposed || seq !== searchSeq) return;
        const msg = err instanceof Error ? err.message : String(err);
        listError.set(t("market.state.load_list_failed", { error: msg }));
      })
      .finally(() => {
        if (disposed || seq !== searchSeq) return;
        loadingList.set(false);
        loadingMore.set(false);
      });
  };

  const fetchDetail = (idOrSlug: string) => {
    const seq = ++detailSeq;
    detailLoading.set(true);
    detailError.set(null);
    void marketBridge.detail(idOrSlug, providerId())
      .then((res) => {
        if (seq !== detailSeq) return;
        detailData.set(res);
        detailError.set(null);
      })
      .catch((err) => {
        if (seq !== detailSeq) return;
        const msg = err instanceof Error ? err.message : String(err);
        detailError.set(t("market.state.load_detail_failed", { error: msg }));
      })
      .finally(() => {
        if (seq !== detailSeq) return;
        detailLoading.set(false);
      });
  };

  // Refresh live Mojang release version list in background.
  try {
    void versionsBridge.refreshCatalog(false)
      .then((fresh) => {
        rawReleaseVersions.set(extractReleaseVersions(fresh));
      })
      .catch(() => {
        // Keep cached/fallback release list when offline.
      });
  } catch {
    // Ignore bridge unavailability.
  }

  const releaseVersionOptions = (): string[] => [
    t("market.all_versions"),
    ...rawReleaseVersions(),
  ];

  const selectedVersionLabel = (): string => {
    const ver = versionFilter();
    return ver === ALL_VERSIONS_VALUE ? t("market.all_versions") : ver;
  };

  const selectVersionByLabel = (label: string) => {
    const next = label === t("market.all_versions") ? ALL_VERSIONS_VALUE : label;
    if (versionFilter() === next) return;
    versionFilter.set(next);
    resetListScroll();
    fetchSearch(false);
  };

  refreshInstalledForTarget();
  fetchCategories(activeCategory(), providerId());
  fetchSearch(false);

  const categorySelectOptions = (): DynamicCategorySelectItem[] => {
    const loc = options.locale();
    const allLabel = allCategoriesLabel(loc);
    const seenLabels = new Set<string>([allLabel]);
    const out: DynamicCategorySelectItem[] = [
      { providerId: null, canonicalKey: null, label: allLabel },
    ];
    for (const cat of dynamicCategories()) {
      let label = localizeCategoryLabel(
        cat.canonicalKey,
        cat.fallbackLabel,
        loc,
      );
      if (seenLabels.has(label)) {
        label = `${label} (${cat.providerId})`;
      }
      seenLabels.add(label);
      out.push({
        providerId: cat.providerId,
        canonicalKey: cat.canonicalKey,
        label,
      });
    }
    return out;
  };

  const selectedCategoryLabel = (): string => {
    const activeId = selectedCategoryProviderId();
    const opts = categorySelectOptions();
    if (!activeId) return opts[0]?.label ?? allCategoriesLabel(options.locale());
    const found = opts.find((opt) => opt.providerId === activeId);
    return found?.label ?? opts[0]?.label ?? allCategoriesLabel(options.locale());
  };

  const selectCategoryByLabel = (label: string) => {
    const found = categorySelectOptions().find((opt) => opt.label === label);
    const nextId = found?.providerId ?? null;
    if (selectedCategoryProviderId() === nextId) return;
    selectedCategoryProviderId.set(nextId);
    resetListScroll();
    fetchSearch(false);
  };

  const hasMore = () =>
    !loadingList() && !loadingMore() && items().length < totalHits();

  const installedCount = (): number => installedIndex().totalCount;

  const isProjectInstalled = (item: MarketProjectSummaryDto): boolean =>
    matchesInstalledIndex(installedIndex(), item);

  const installForInstance = async (
    projectId: string,
    inst: InstanceDto,
    versionId: string | null = null,
    preferredGameVersion: string | null = null,
  ) => {
    installDrawerOpen.set(false);
    installVersionId.set(null);
    installPreferredGameVersion.set(null);
    if (installingProjectId() !== null) return;

    installingProjectId.set(projectId);
    showToast(
      "info",
      t("market.state.queuing_install", { instance: inst.name }),
      0,
    );

    try {
      const outcome = await marketBridge.installToInstance(
        projectId,
        inst.id,
        versionId ?? undefined,
        preferredGameVersion ?? undefined,
        providerId(),
      );
      if (targetInst && inst.id === targetInst.id) {
        const prev = installedIndex();
        const nextIds = new Set(prev.projectIds);
        nextIds.add(outcome.projectId.trim().toLowerCase());
        installedIndex.set({
          projectIds: nextIds,
          slugs: prev.slugs,
          names: prev.names,
          totalCount: prev.totalCount + 1,
        });
        refreshInstalledForTarget();
      }
      const depSuffix =
        outcome.resolvedDependencies > 0
          ? outcome.resolvedDependencyNames.length > 0
            ? t("market.state.dep_suffix_named", {
                deps: outcome.resolvedDependencyNames.join(
                  t("market.install_drawer.deps_sep"),
                ),
              })
            : t("market.state.dep_suffix_count", {
                count: outcome.resolvedDependencies,
              })
          : t("market.state.dep_suffix_none");
      showToast(
        "success",
        t("market.state.queued_success", {
          title: outcome.projectTitle,
          version: outcome.versionNumber,
          depSuffix,
          instance: outcome.instanceName,
        }),
        4500,
      );
      options.onDownloadStarted?.();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showToast("danger", t("market.state.install_failed", { error: msg }), 6000);
    } finally {
      installingProjectId.set(null);
    }
  };

  return {
    targetInstance: targetInst,
    availableProviders,
    providerId,
    setProviderId: (next) => {
      const normalized = next.trim().toLowerCase();
      if (!normalized || providerId() === normalized) return;
      providerId.set(normalized);
      selectedCategoryProviderId.set(null);
      dynamicCategories.set([]);
      resetListScroll();
      fetchCategories(activeCategory(), normalized);
      fetchSearch(false);
    },
    activeCategory,
    setActiveCategory: (kind) => {
      if (activeCategory() === kind) return;
      activeCategory.set(kind);
      selectedCategoryProviderId.set(null);
      resetListScroll();
      fetchCategories(kind, providerId());
      fetchSearch(false);
    },
    loaderFilter,
    setLoaderFilter: (loader) => {
      if (loaderFilter() === loader) return;
      loaderFilter.set(loader);
      resetListScroll();
      fetchSearch(false);
    },
    versionFilter,
    setVersionFilter: (version) => {
      if (versionFilter() === version) return;
      versionFilter.set(version);
      resetListScroll();
      fetchSearch(false);
    },
    selectedVersionLabel,
    selectVersionByLabel,
    releaseVersionOptions,
    dynamicCategories,
    categorySelectOptions,
    selectedCategoryLabel,
    selectCategoryByLabel,
    sortBy,
    setSortBy: (sort) => {
      if (sortBy() === sort) return;
      sortBy.set(sort);
      resetListScroll();
      fetchSearch(false);
    },
    searchQuery,
    setSearchQuery: (query) => searchQuery.set(query),
    submitSearch: () => {
      resetListScroll();
      fetchSearch(false);
    },
    resetFilters: () => {
      if (!targetInst) {
        loaderFilter.set("all");
        versionFilter.set(ALL_VERSIONS_VALUE);
      }
      selectedCategoryProviderId.set(null);
      sortBy.set("downloads");
      searchQuery.set("");
      resetListScroll();
      fetchSearch(false);
    },
    refreshList: () => {
      resetListScroll();
      fetchSearch(false, true);
    },
    loadMore: () => {
      if (hasMore()) fetchSearch(true);
    },
    items,
    totalHits,
    loadingList,
    loadingMore,
    hasMore,
    listError,
    listScrollY,
    listScrollSeq,
    recordListScrollY,
    focusedProjectId,
    setFocusedProjectId: (id) => focusedProjectId.set(id),
    detailSummary,
    detailData,
    detailLoading,
    detailError,
    openDetail: (summary) => {
      listScrollY.set(lastListScrollY);
      focusedProjectId.set(summary.id);
      detailSummary.set(summary);
      detailData.set(null);
      fetchDetail(summary.id);
    },
    retryDetail: () => {
      const cur = detailSummary();
      if (cur) fetchDetail(cur.id);
    },
    closeDetail: () => {
      detailSeq += 1;
      installDrawerOpen.set(false);
      installVersionId.set(null);
      installPreferredGameVersion.set(null);
      listScrollY.set(lastListScrollY);
      listScrollSeq.set(listScrollSeq() + 1);
      detailSummary.set(null);
      detailData.set(null);
      detailError.set(null);
      detailLoading.set(false);
    },
    searchDialogOpen,
    setSearchDialogOpen: (open) => searchDialogOpen.set(open),
    installDrawerOpen,
    installVersionId,
    installPreferredGameVersion,
    openInstallDrawer: (versionId = null, preferredGameVersion = null) => {
      installVersionId.set(versionId);
      installPreferredGameVersion.set(preferredGameVersion);
      installDrawerOpen.set(true);
    },
    closeInstallDrawer: () => {
      installDrawerOpen.set(false);
      installVersionId.set(null);
      installPreferredGameVersion.set(null);
    },
    installingProjectId,
    installedCount,
    isProjectInstalled,
    quickInstallToTarget: (item, versionId = null, preferredGameVersion = null) => {
      if (!targetInst) return;
      void installForInstance(
        item.id,
        targetInst,
        versionId,
        preferredGameVersion ?? targetInst.gameVersion,
      );
    },
    installForInstance,
    toastMessage,
    toastTone,
    dismissToast: () => toastMessage.set(null),
  };
}
