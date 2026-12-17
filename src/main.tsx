import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  ArrowLeft,
  ArrowRight,
  ChevronDown,
  ChevronRight,
  CircleCheck,
  Download,
  File,
  Folder,
  FolderOpen,
  History,
  Layers3,
  ListFilter,
  Pause,
  Play,
  Plus,
  Search,
  Settings2,
  ShieldCheck,
  Sparkles,
  X,
} from "lucide-react";
import "./styles.css";

type Rule = { extension: string; contains: string; destination: string };
type Options = {
  mode: string;
  recursive: boolean;
  minimumAgeMinutes: number;
  naming: string;
  ignore: string[];
  rules: Rule[];
};
type Watch = {
  folder: string;
  options: Options;
  enabled: boolean;
  intervalMinutes: number;
};
type Config = {
  defaults: Options;
  presets: { name: string; rules: Rule[] }[];
  watches: Watch[];
};
type Summary = {
  planId: string;
  folder: string;
  files: number;
  bytes: number;
  categories: Record<string, { files: number; bytes: number }>;
  skipped: Record<string, number>;
};
type Status = {
  stage: string;
  done: number;
  total: number;
  paused: boolean;
  message: string;
  summary?: Summary;
  runId?: string;
  moved: number;
  bytes: number;
  folders: number;
  skipped: number;
  error?: string;
};
type Move = {
  id: number;
  source: string;
  destination: string;
  category: string;
  size: number;
};
type Run = {
  id: string;
  folder: string;
  created: string;
  status: string;
  moved: number;
  reverted: number;
  bytes: number;
};
type Indexed = {
  path: string;
  name: string;
  size: number;
  source: string;
  category: string;
  sourceUrl?: string;
};
const defaults: Options = {
  mode: "type",
  recursive: false,
  minimumAgeMinutes: 5,
  naming: "original",
  ignore: [],
  rules: [],
};
const idle: Status = {
  stage: "idle",
  done: 0,
  total: 0,
  paused: false,
  message: "",
  moved: 0,
  bytes: 0,
  folders: 0,
  skipped: 0,
};
const modes = [
  ["type", "By type", "PDFs, images, documents and more"],
  ["date", "Type + date", "Type / year / month"],
  ["source", "By source", "WhatsApp, browser and other sources"],
  ["smart", "Smart", "Invoices, notes, resumes and more"],
];
const size = (n: number) =>
  n === 0
    ? "0 B"
    : `${(n / 1024 ** Math.min(4, Math.floor(Math.log(n) / Math.log(1024)))).toLocaleString(undefined, { maximumFractionDigits: 1 })} ${["B", "KB", "MB", "GB", "TB"][Math.min(4, Math.floor(Math.log(n) / Math.log(1024)))]}`;
const name = (path: string) =>
  path.split(/[\\/]/).filter(Boolean).at(-1) || path;
const relative = (path: string, root: string) =>
  path.startsWith(root) ? path.slice(root.length).replace(/^[\\/]/, "") : path;
const count = (n: number) => n.toLocaleString();
const errorMessage = (e: unknown) =>
  typeof e === "string" ? e : e instanceof Error ? e.message : String(e);

type FolderNode = {
  path: string;
  name: string;
  depth: number;
  files: number;
  categories: string[];
};

function destinationTree(categories: Summary["categories"]): FolderNode[] {
  const nodes = new Map<string, FolderNode>();
  for (const [category, info] of Object.entries(categories)) {
    const parts = category.split("/");
    parts.forEach((part, depth) => {
      const path = parts.slice(0, depth + 1).join("/");
      const node = nodes.get(path) ?? {
        path,
        name: part,
        depth,
        files: 0,
        categories: [],
      };
      node.files += info.files;
      node.categories.push(category);
      nodes.set(path, node);
    });
  }
  return [...nodes.values()].sort((a, b) => a.path.localeCompare(b.path));
}

function App() {
  const [tab, setTab] = useState("Organize");
  const [folder, setFolder] = useState("");
  const [quick, setQuick] = useState<[string, string][]>([]);
  const [options, setOptions] = useState(defaults);
  const [config, setConfig] = useState<Config>({
    defaults,
    presets: [],
    watches: [],
  });
  const [status, setStatus] = useState(idle);
  const [summary, setSummary] = useState<Summary>();
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [excluded, setExcluded] = useState<Set<number>>(new Set());
  const [excludedCategories, setExcludedCategories] = useState<Set<string>>(
    new Set(),
  );
  const [excludedSizes, setExcludedSizes] = useState<
    Map<number, { size: number; category: string }>
  >(new Map());
  const [category, setCategory] = useState("");
  const [offset, setOffset] = useState(0);
  const [rows, setRows] = useState<Move[]>([]);
  const [runs, setRuns] = useState<Run[]>([]);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<Indexed[]>([]);
  const [rulesOpen, setRulesOpen] = useState(false);
  const [presetName, setPresetName] = useState("");
  const [dataPath, setDataPath] = useState("");
  const [confirm, setConfirm] = useState(false);
  const [watchFolder, setWatchFolder] = useState("");
  const lastPlan = useRef<string | undefined>(undefined);
  const lastError = useRef<string | undefined>(undefined);
  const busy = ["scanning", "applying", "undoing"].includes(status.stage);
  const call = useCallback(
    async <T,>(command: string, args?: Record<string, unknown>) => {
      setError("");
      try {
        return await invoke<T>(command, args);
      } catch (e) {
        setError(errorMessage(e));
        return undefined;
      }
    },
    [],
  );
  useEffect(() => {
    void (async () => {
      const paths = await call<[string, string][]>("folders");
      if (paths) {
        setQuick(paths);
        setFolder(paths[0]?.[1] || "");
      }
      const saved = await call<Config>("settings");
      if (saved) {
        setConfig(saved);
        setOptions(saved.defaults);
      }
      const path = await call<string>("data_folder");
      if (path) setDataPath(path);
    })();
  }, [call]);
  useEffect(() => {
    let active = true;
    const poll = async () => {
      try {
        const next = await invoke<Status>("progress");
        if (!active) return;
        setStatus(next);
        if (next.summary && lastPlan.current !== next.summary.planId) {
          lastPlan.current = next.summary.planId;
          setSummary(next.summary);
          setExcluded(new Set());
          setExcludedCategories(new Set());
          setExcludedSizes(new Map());
          setCategory("");
          setOffset(0);
        }
        if (next.error && next.error !== lastError.current)
          setError(next.error);
        lastError.current = next.error;
      } catch (e) {
        if (active) setError(errorMessage(e));
      }
    };
    void poll();
    const timer = setInterval(poll, 500);
    return () => {
      active = false;
      clearInterval(timer);
    };
  }, []);
  useEffect(() => {
    let active = true;
    if (!summary) return;
    invoke<Move[]>("preview", {
      planId: summary.planId,
      category,
      offset,
      limit: 100,
    })
      .then((value) => {
        if (active) setRows(value);
      })
      .catch((e) => {
        if (active) setError(errorMessage(e));
      });
    return () => {
      active = false;
    };
  }, [summary, category, offset]);
  useEffect(() => {
    if (tab === "History" || ["complete", "undone"].includes(status.stage))
      void call<Run[]>("history").then((value) => value && setRuns(value));
  }, [tab, status.stage, call]);
  useEffect(() => {
    if (tab !== "Search") return;
    let active = true;
    const timer = setTimeout(
      () =>
        void invoke<Indexed[]>("search", { query })
          .then((r) => active && setResults(r))
          .catch((e) => active && setError(errorMessage(e))),
      180,
    );
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [query, tab]);
  const selected = useMemo(() => {
    if (!summary) return { files: 0, bytes: 0 };
    let files = summary.files,
      bytes = summary.bytes;
    for (const key of excludedCategories) {
      files -= summary.categories[key]?.files || 0;
      bytes -= summary.categories[key]?.bytes || 0;
    }
    for (const [id, row] of excludedSizes) {
      if (excluded.has(id) && !excludedCategories.has(row.category)) {
        files--;
        bytes -= row.size;
      }
    }
    return { files, bytes };
  }, [summary, excluded, excludedCategories, excludedSizes]);
  const choose = async (set: (v: string) => void) => {
    try {
      const selected = await open({ directory: true, multiple: false });
      if (typeof selected === "string") set(selected);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const change = (value: Partial<Options>) =>
    setOptions((prev) => ({ ...prev, ...value }));
  const doScan = async () => {
    setSummary(undefined);
    setRows([]);
    setNotice("");
    setStatus({ ...idle, stage: "scanning" });
    try {
      await invoke("scan", { folder, options });
    } catch (e) {
      setStatus(idle);
      setError(errorMessage(e));
    }
  };
  const args = () => ({
    planId: summary?.planId,
    excludeIds: [...excluded],
    excludeCategories: [...excludedCategories],
  });
  const apply = async (confirmed = false) => {
    if (selected.files > 100 && !confirmed) {
      setConfirm(true);
      return;
    }
    setConfirm(false);
    setNotice("");
    await call("apply", { ...args(), confirmed });
  };
  const undo = async (id: string) => {
    setNotice("");
    await call("undo", { runId: id });
    setTab("Organize");
  };
  const exportReport = async () => {
    try {
      const path = await save({
        defaultPath: "organizer-dry-run.csv",
        filters: [{ name: "CSV", extensions: ["csv"] }],
      });
      if (path) {
        await invoke("export_report", { ...args(), path });
        setNotice("Dry run report saved.");
      }
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const saveConfig = async (value: Config) => {
    try {
      await invoke("save_settings", { value });
      setConfig(value);
      setNotice("Settings saved.");
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const toggleRow = (row: Move) => {
    setExcluded((previous) => {
      const next = new Set(previous);
      next.has(row.id) ? next.delete(row.id) : next.add(row.id);
      return next;
    });
    setExcludedSizes((prev) =>
      new Map(prev).set(row.id, { size: row.size, category: row.category }),
    );
  };
  const toggleCategories = (keys: string[]) =>
    setExcludedCategories((prev) => {
      const next = new Set(prev);
      const allExcluded = keys.every((key) => prev.has(key));
      keys.forEach((key) => (allExcluded ? next.delete(key) : next.add(key)));
      return next;
    });
  const reviewing = Boolean(summary && status.stage === "review");
  const completed = ["complete", "undone"].includes(status.stage);
  const tree = useMemo(
    () => destinationTree(summary?.categories ?? {}),
    [summary],
  );
  const totalRows = category
    ? tree.find((node) => node.path === category)?.files || 0
    : summary?.files || 0;

  return (
    <div className="shell">
      <aside className="rail">
        <div className="brand">
          <span className="brand-icon">
            <FolderOpen size={25} />
            <span />
          </span>
          <div>
            WhereDidISave<small>Personal file space</small>
          </div>
        </div>
        <nav aria-label="Main navigation">
          {[
            ["Search", Search],
            ["Organize", Layers3],
            ["History", History],
            ["Settings", Settings2],
          ].map(([label, Icon]) => {
            const Item = Icon as typeof Search;
            return (
              <button
                key={label as string}
                className={tab === label ? "nav active" : "nav"}
                onClick={() => {
                  setTab(label as string);
                  setNotice("");
                }}
              >
                <Item size={18} />
                {label as string}
              </button>
            );
          })}
        </nav>
        <div className="rail-foot">
          <ShieldCheck size={18} />
          <div>
            Local by design<small>Your files stay on this device.</small>
          </div>
        </div>
      </aside>
      <main>
        <header className="top">
          <div className="crumb">
            Workspace <ChevronRight size={14} /> {tab}
          </div>
          <span className="local">
            <i /> On this device
          </span>
        </header>
        {(error || notice) && (
          <div
            role={error ? "alert" : "status"}
            className={error ? "alert error" : "alert success"}
          >
            {error || notice}
            <button
              aria-label="Dismiss message"
              onClick={() => {
                setError("");
                setNotice("");
              }}
            >
              <X size={17} />
            </button>
          </div>
        )}
        {tab === "Organize" && (
          <>
            <div className="page-title">
              <div>
                <h1>Smart Organizer</h1>
                <p>
                  Give your files a place to belong, with a preview before
                  anything moves.
                </p>
              </div>
              <button className="secondary" onClick={() => setTab("History")}>
                <History size={16} /> History
              </button>
            </div>
            <div className="steps" aria-label="Organization steps">
              <span className={!reviewing && !completed ? "current" : ""}>
                <b>1</b> Choose folder
              </span>
              <i />
              <span className={reviewing ? "current" : ""}>
                <b>2</b> Review changes
              </span>
              <i />
              <span className={completed ? "current" : ""}>
                <b>3</b> Complete
              </span>
            </div>
            {busy ? (
              <section className="panel job">
                <div className="job-icon">
                  <Layers3 size={30} />
                </div>
                <h2>
                  {status.stage === "scanning"
                    ? "Scanning folder"
                    : status.stage === "applying"
                      ? "Organizing files"
                      : "Restoring files"}
                </h2>
                <p>{status.message || "Checking files safely…"}</p>
                <progress
                  max={status.total || 1}
                  value={status.total ? status.done : undefined}
                />
                <div className="job-meta">
                  {count(status.done)}{" "}
                  {status.total
                    ? `of ${count(status.total)}`
                    : "entries checked"}
                </div>
                <div className="buttons">
                  <button
                    className="secondary"
                    onClick={() => call("pause", { paused: !status.paused })}
                  >
                    {status.paused ? <Play size={16} /> : <Pause size={16} />}{" "}
                    {status.paused ? "Resume" : "Pause"}
                  </button>
                  <button className="secondary" onClick={() => call("cancel")}>
                    Cancel
                  </button>
                </div>
              </section>
            ) : completed ? (
              <section className="panel job">
                <div className="success-icon">
                  <CircleCheck size={40} />
                </div>
                <h2>
                  {status.stage === "undone"
                    ? `Restored ${count(status.moved)} files`
                    : `Organized ${count(status.moved)} files`}
                </h2>
                <p>
                  {status.stage === "complete"
                    ? `Into ${status.folders} folders · ${size(status.bytes)}`
                    : size(status.bytes)}
                  {status.skipped ? ` · ${status.skipped} skipped` : ""}
                </p>
                <p>{status.message}</p>
                <div className="buttons">
                  {status.stage === "complete" &&
                    status.runId &&
                    status.moved > 0 && (
                      <button
                        className="primary"
                        onClick={() => undo(status.runId!)}
                      >
                        <ArrowLeft size={17} /> Undo this run
                      </button>
                    )}
                  <button
                    className="secondary"
                    onClick={() => {
                      setStatus(idle);
                      setSummary(undefined);
                      void invoke("reset_progress").catch(() => {});
                    }}
                  >
                    Organize another folder
                  </button>
                  <button
                    className="secondary"
                    onClick={() => setTab("History")}
                  >
                    View history
                  </button>
                </div>
              </section>
            ) : reviewing && summary ? (
              <>
                <section className="summary-strip">
                  <div>
                    <span>Ready to move</span>
                    <strong>{count(selected.files)}</strong>
                    <small>of {count(summary.files)} planned files</small>
                  </div>
                  <div>
                    <span>Destination folders</span>
                    <strong>
                      {Object.keys(summary.categories).length -
                        excludedCategories.size}
                    </strong>
                    <small>within {name(summary.folder)}</small>
                  </div>
                  <div>
                    <span>Data to move</span>
                    <strong>{size(selected.bytes)}</strong>
                    <small>Files retain their contents</small>
                  </div>
                </section>
                <section className="panel review">
                  <div className="panel-head">
                    <div>
                      <h2>Review changes</h2>
                      <p>{summary.folder}</p>
                    </div>
                    <button className="secondary" onClick={exportReport}>
                      <Download size={16} /> Dry run CSV
                    </button>
                  </div>
                  <div className="review-layout">
                    <aside className="tree">
                      <div className="tree-title">After · folders</div>
                      <button
                        className={!category ? "tree-row chosen" : "tree-row"}
                        onClick={() => {
                          setCategory("");
                          setOffset(0);
                        }}
                      >
                        <FolderOpen size={17} />
                        <span>All files</span>
                        <small>{count(summary.files)}</small>
                      </button>
                      {tree.map((node) => (
                        <div
                          key={node.path}
                          className={
                            "tree-row " +
                            (category === node.path ? "chosen" : "")
                          }
                          style={{ paddingLeft: 8 + node.depth * 13 }}
                        >
                          <input
                            type="checkbox"
                            aria-label={`Include ${node.path}`}
                            checked={node.categories.every(
                              (key) => !excludedCategories.has(key),
                            )}
                            ref={(input) => {
                              if (input)
                                input.indeterminate =
                                  node.categories.some((key) =>
                                    excludedCategories.has(key),
                                  ) &&
                                  node.categories.some(
                                    (key) => !excludedCategories.has(key),
                                  );
                            }}
                            onChange={() => toggleCategories(node.categories)}
                          />
                          <button
                            onClick={() => {
                              setCategory(node.path);
                              setOffset(0);
                            }}
                            title={node.path}
                          >
                            <Folder size={16} />
                            <span>{node.name}</span>
                            <small>{count(node.files)}</small>
                          </button>
                        </div>
                      ))}
                    </aside>
                    <div className="moves">
                      <div className="table-head">
                        <span>Before · current location</span>
                        <span>After · destination</span>
                      </div>
                      <div className="table-body">
                        {rows.map((row) => (
                          <div className="move-row" key={row.id}>
                            <label>
                              <input
                                type="checkbox"
                                aria-label={`Include ${name(row.source)}`}
                                disabled={excludedCategories.has(row.category)}
                                checked={
                                  !excluded.has(row.id) &&
                                  !excludedCategories.has(row.category)
                                }
                                onChange={() => toggleRow(row)}
                              />
                              <File size={16} />
                              <span title={row.source}>
                                {relative(row.source, summary.folder)}
                              </span>
                              <small>{size(row.size)}</small>
                            </label>
                            <div>
                              <ArrowRight size={14} />
                              <span title={row.destination}>
                                {relative(row.destination, summary.folder)}
                              </span>
                            </div>
                          </div>
                        ))}
                        {!rows.length && (
                          <p className="empty">
                            No files to move in this selection.
                          </p>
                        )}
                      </div>
                      <div className="pagination">
                        <span>
                          {totalRows
                            ? `${offset + 1}–${Math.min(offset + 100, totalRows)} of ${count(totalRows)}`
                            : "0 files"}
                        </span>
                        <button
                          className="secondary"
                          disabled={offset === 0}
                          onClick={() => setOffset((v) => Math.max(0, v - 100))}
                        >
                          Previous
                        </button>
                        <button
                          className="secondary"
                          disabled={offset + 100 >= totalRows}
                          onClick={() => setOffset((v) => v + 100)}
                        >
                          Next
                        </button>
                      </div>
                    </div>
                  </div>
                  <div className="review-foot">
                    <div>
                      <ShieldCheck size={17} />{" "}
                      {Object.values(summary.skipped).reduce(
                        (a, b) => a + b,
                        0,
                      )}{" "}
                      entries skipped for safety{" "}
                      <details>
                        <summary>Details</summary>
                        {Object.entries(summary.skipped).map(([k, v]) => (
                          <div key={k}>
                            {k}: {count(v)}
                          </div>
                        ))}
                      </details>
                    </div>
                    <button
                      className="secondary"
                      onClick={() => {
                        setSummary(undefined);
                        setStatus(idle);
                        void invoke("reset_progress").catch(() => {});
                      }}
                    >
                      Back
                    </button>
                    <button
                      className="primary"
                      disabled={!selected.files}
                      onClick={() => apply()}
                    >
                      Apply {count(selected.files)} moves{" "}
                      <ArrowRight size={17} />
                    </button>
                  </div>
                </section>
              </>
            ) : (
              <>
                <section className="panel">
                  <div className="panel-head">
                    <div>
                      <h2>Choose a folder</h2>
                      <p>Select a location to scan for unorganized files.</p>
                    </div>
                    <FolderOpen className="accent" size={24} />
                  </div>
                  <div className="quick-folders">
                    {quick.map(([label, path]) => (
                      <button
                        className={
                          folder === path
                            ? "folder-choice selected"
                            : "folder-choice"
                        }
                        key={label}
                        onClick={() => setFolder(path)}
                      >
                        <Folder size={22} />
                        <span>{label}</span>
                        {folder === path && <CircleCheck size={16} />}
                      </button>
                    ))}
                  </div>
                  <div className="path-picker">
                    <FolderOpen size={19} />
                    <input
                      aria-label="Selected folder"
                      value={folder}
                      onChange={(e) => setFolder(e.target.value)}
                      placeholder="Choose or enter a folder path"
                    />
                    <button
                      className="secondary"
                      onClick={() => choose(setFolder)}
                    >
                      Browse
                    </button>
                  </div>
                </section>
                <section className="panel">
                  <div className="panel-head">
                    <div>
                      <h2>Organization mode</h2>
                      <p>Choose how files will be grouped.</p>
                    </div>
                    <ListFilter className="accent" size={24} />
                  </div>
                  <div className="mode-grid">
                    {modes.map(([value, label, description]) => (
                      <label
                        key={value}
                        className={
                          options.mode === value ? "mode selected" : "mode"
                        }
                      >
                        <input
                          type="radio"
                          name="mode"
                          checked={options.mode === value}
                          onChange={() => change({ mode: value })}
                        />
                        <span>
                          <strong>{label}</strong>
                          <small>{description}</small>
                        </span>
                        {value === "smart" && <Sparkles size={16} />}
                      </label>
                    ))}
                  </div>
                  <div className="options-row">
                    <label>
                      <input
                        type="checkbox"
                        checked={options.recursive}
                        onChange={(e) =>
                          change({ recursive: e.target.checked })
                        }
                      />{" "}
                      Include subfolders
                    </label>
                    <button
                      className="text-button"
                      onClick={() => setRulesOpen((v) => !v)}
                    >
                      Custom rules{" "}
                      {rulesOpen ? (
                        <ChevronDown size={16} />
                      ) : (
                        <ChevronRight size={16} />
                      )}{" "}
                      {options.rules.length > 0 && `(${options.rules.length})`}
                    </button>
                  </div>
                  {rulesOpen && (
                    <div className="rules">
                      <div className="rule-labels">
                        <span>Extension</span>
                        <span>Name contains</span>
                        <span>Destination folder</span>
                      </div>
                      {options.rules.map((rule, i) => (
                        <div className="rule" key={i}>
                          {(
                            ["extension", "contains", "destination"] as const
                          ).map((field) => (
                            <input
                              key={field}
                              aria-label={field}
                              value={rule[field]}
                              placeholder={
                                field === "extension"
                                  ? ".pdf"
                                  : field === "contains"
                                    ? "invoice"
                                    : "Finance/Invoices"
                              }
                              onChange={(e) =>
                                change({
                                  rules: options.rules.map((r, j) =>
                                    j === i
                                      ? { ...r, [field]: e.target.value }
                                      : r,
                                  ),
                                })
                              }
                            />
                          ))}
                          <button
                            className="icon-button"
                            aria-label="Remove rule"
                            onClick={() =>
                              change({
                                rules: options.rules.filter((_, j) => i !== j),
                              })
                            }
                          >
                            <X size={17} />
                          </button>
                        </div>
                      ))}
                      <div className="buttons left">
                        <button
                          className="secondary"
                          onClick={() =>
                            change({
                              rules: [
                                ...options.rules,
                                {
                                  extension: "",
                                  contains: "",
                                  destination: "",
                                },
                              ],
                            })
                          }
                        >
                          <Plus size={16} /> Add rule
                        </button>
                        <input
                          aria-label="Preset name"
                          value={presetName}
                          onChange={(e) => setPresetName(e.target.value)}
                          placeholder="Preset name"
                        />
                        <button
                          className="secondary"
                          disabled={!presetName.trim() || !options.rules.length}
                          onClick={() =>
                            saveConfig({
                              ...config,
                              presets: [
                                ...config.presets.filter(
                                  (p) => p.name !== presetName,
                                ),
                                { name: presetName, rules: options.rules },
                              ],
                            })
                          }
                        >
                          Save preset
                        </button>
                        <select
                          aria-label="Load preset"
                          value=""
                          onChange={(e) => {
                            const preset = config.presets.find(
                              (p) => p.name === e.target.value,
                            );
                            if (preset) change({ rules: preset.rules });
                          }}
                        >
                          <option value="">Load preset…</option>
                          {config.presets.map((p) => (
                            <option key={p.name}>{p.name}</option>
                          ))}
                        </select>
                      </div>
                    </div>
                  )}
                </section>
                <section className="scan-bar">
                  <div className="safe-note">
                    <ShieldCheck size={21} />
                    <div>
                      <strong>You're in control</strong>
                      <small>
                        Scanning only creates a preview. Open, recent and
                        protected files are skipped.
                      </small>
                    </div>
                  </div>
                  <button
                    className="primary large"
                    disabled={!folder.trim()}
                    onClick={doScan}
                  >
                    <Search size={18} /> Scan folder <ArrowRight size={18} />
                  </button>
                </section>
              </>
            )}
          </>
        )}
        {tab === "History" && (
          <>
            <div className="page-title">
              <div>
                <h1>Organization history</h1>
                <p>
                  Review and restore completed moves, even after restarting the
                  app.
                </p>
              </div>
            </div>
            <section className="panel">
              {runs.length ? (
                runs.map((run) => (
                  <div className="history-row" key={run.id}>
                    <div className="history-icon">
                      <History size={20} />
                    </div>
                    <div>
                      <strong>{name(run.folder)}</strong>
                      <small title={run.folder}>{run.folder}</small>
                    </div>
                    <div>
                      {count(run.moved)} moved{" "}
                      <small>
                        {run.reverted} restored · {size(run.bytes)}
                      </small>
                    </div>
                    <div>
                      {run.status}
                      <small>{run.created} UTC</small>
                    </div>
                    <button
                      className="secondary"
                      disabled={busy || run.reverted >= run.moved}
                      onClick={() => undo(run.id)}
                    >
                      Undo
                    </button>
                  </div>
                ))
              ) : (
                <div className="empty">
                  Your organization runs will appear here.
                </div>
              )}
            </section>
          </>
        )}
        {tab === "Search" && (
          <>
            <div className="page-title">
              <div>
                <h1>Find your files</h1>
                <p>
                  Search indexed filenames, categories and source information.
                </p>
              </div>
            </div>
            <section className="panel">
              <div className="path-picker">
                <Search size={19} />
                <input
                  aria-label="Search indexed files"
                  autoFocus
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="Search filename, source or category"
                />
              </div>
              {results.map((file, i) => (
                <div className="result" key={file.path + i}>
                  <File size={22} />
                  <div>
                    <strong>{file.name}</strong>
                    <small title={file.path}>{file.path}</small>
                    <span className="chip">{file.source}</span>
                    {file.category && (
                      <span className="chip">{file.category}</span>
                    )}
                    {file.sourceUrl && <small>{file.sourceUrl}</small>}
                  </div>
                  <span>{size(file.size)}</span>
                </div>
              ))}
              {!results.length && (
                <div className="empty">
                  No indexed files found. Scan a folder in Organize to index
                  eligible files.
                </div>
              )}
            </section>
          </>
        )}
        {tab === "Settings" && (
          <>
            <div className="page-title">
              <div>
                <h1>Settings</h1>
                <p>Choose how the organizer behaves on your device.</p>
              </div>
              <button
                className="primary"
                onClick={() => {
                  saveConfig({ ...config, defaults: options });
                }}
              >
                Save settings
              </button>
            </div>
            <section className="panel settings-panel">
              <h2>Organization defaults</h2>
              <label>
                Default grouping
                <select
                  value={options.mode}
                  onChange={(e) => change({ mode: e.target.value })}
                >
                  {modes.map(([v, l]) => (
                    <option key={v} value={v}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Filename style
                <select
                  value={options.naming}
                  onChange={(e) => change({ naming: e.target.value })}
                >
                  <option value="original">Keep original</option>
                  <option value="lowercase">Lowercase</option>
                  <option value="underscores">
                    Replace spaces with underscores
                  </option>
                </select>
              </label>
              <label>
                Minimum file age (minutes)
                <input
                  type="number"
                  min={3}
                  value={options.minimumAgeMinutes}
                  onChange={(e) =>
                    change({
                      minimumAgeMinutes: Math.max(3, Number(e.target.value)),
                    })
                  }
                />
              </label>
              <label>
                Ignore paths containing these terms (one per line)
                <textarea
                  value={options.ignore.join("\n")}
                  onChange={(e) =>
                    change({ ignore: e.target.value.split("\n") })
                  }
                />
              </label>
              <label className="inline">
                <input
                  type="checkbox"
                  checked={options.recursive}
                  onChange={(e) => change({ recursive: e.target.checked })}
                />{" "}
                Include subfolders by default
              </label>
            </section>
            <section className="panel settings-panel">
              <h2>Auto-organize</h2>
              <p>
                Off for new folders. Enabled folders are checked at the selected
                interval while the app is running.
              </p>
              {config.watches.map((watch, i) => (
                <div className="watch" key={watch.folder}>
                  <span title={watch.folder}>{watch.folder}</span>
                  <label className="inline">
                    <input
                      type="checkbox"
                      checked={watch.enabled}
                      onChange={(e) =>
                        setConfig({
                          ...config,
                          watches: config.watches.map((w, j) =>
                            i === j ? { ...w, enabled: e.target.checked } : w,
                          ),
                        })
                      }
                    />{" "}
                    Enabled
                  </label>
                  <input
                    aria-label="Interval in minutes"
                    type="number"
                    min={1}
                    value={watch.intervalMinutes}
                    onChange={(e) =>
                      setConfig({
                        ...config,
                        watches: config.watches.map((w, j) =>
                          i === j
                            ? {
                                ...w,
                                intervalMinutes: Math.max(
                                  1,
                                  Number(e.target.value),
                                ),
                              }
                            : w,
                        ),
                      })
                    }
                  />
                  <span>min</span>
                  <button
                    className="icon-button"
                    aria-label="Remove watched folder"
                    onClick={() =>
                      setConfig({
                        ...config,
                        watches: config.watches.filter((_, j) => i !== j),
                      })
                    }
                  >
                    <X size={16} />
                  </button>
                </div>
              ))}
              <div className="path-picker">
                <input
                  aria-label="Auto-organize folder"
                  placeholder="Choose a folder"
                  value={watchFolder}
                  onChange={(e) => setWatchFolder(e.target.value)}
                />
                <button
                  className="secondary"
                  onClick={() => choose(setWatchFolder)}
                >
                  Browse
                </button>
                <button
                  className="secondary"
                  disabled={
                    !watchFolder ||
                    config.watches.some((w) => w.folder === watchFolder)
                  }
                  onClick={() => {
                    setConfig({
                      ...config,
                      watches: [
                        ...config.watches,
                        {
                          folder: watchFolder,
                          options: { ...options },
                          enabled: false,
                          intervalMinutes: 5,
                        },
                      ],
                    });
                    setWatchFolder("");
                  }}
                >
                  Add
                </button>
              </div>
            </section>
            <section className="panel settings-panel">
              <h2>Local data</h2>
              <p>
                The local SQLite index, preferences and move history are stored
                here.
              </p>
              <code>{dataPath}</code>
            </section>
          </>
        )}
      </main>
      {confirm && (
        <div className="modal-backdrop">
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="confirm-title"
            className="modal"
          >
            <h2 id="confirm-title">Apply {count(selected.files)} moves?</h2>
            <p>
              This run will move {size(selected.bytes)} of files. You can undo
              completed moves from history.
            </p>
            <div className="buttons">
              <button className="secondary" onClick={() => setConfirm(false)}>
                Cancel
              </button>
              <button className="primary" onClick={() => apply(true)}>
                Confirm and apply
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
