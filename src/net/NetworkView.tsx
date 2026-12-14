import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  AlertTriangle,
  Cable,
  CheckCircle2,
  ClipboardCopy,
  Gauge,
  Laptop,
  RefreshCw,
  Router,
  ShieldAlert,
  Sparkles,
  Wifi,
  WifiOff,
} from "lucide-react";
import {
  netApi,
  type ActiveNetApp,
  type NetPlan,
  type NetworkDevice,
  type NetworkSnapshot,
  type SpeedTestProgress,
  type SpeedTestRecord,
} from "./lib/api";

type NetTab = "speed" | "apps" | "devices";

export function NetworkView() {
  const [tab, setTab] = useState<NetTab>("speed");
  const [snapshot, setSnapshot] = useState<NetworkSnapshot | null>(null);
  const [loadingSnap, setLoadingSnap] = useState(true);
  const [notice, setNotice] = useState<string | null>(null);

  // Speed test & plan
  const [plan, setPlan] = useState<NetPlan>({
    plan_down_mbps: null,
    plan_up_mbps: null,
  });
  const [planDownDraft, setPlanDownDraft] = useState("");
  const [planUpDraft, setPlanUpDraft] = useState("");
  const [history, setHistory] = useState<SpeedTestRecord[]>([]);
  const [testing, setTesting] = useState(false);
  const [progress, setProgress] = useState<SpeedTestProgress | null>(null);
  const [testError, setTestError] = useState<string | null>(null);

  // Active apps
  const [apps, setApps] = useState<ActiveNetApp[]>([]);

  // Devices
  const [devices, setDevices] = useState<NetworkDevice[]>([]);
  const [scanning, setScanning] = useState(false);
  const [editingMac, setEditingMac] = useState<string | null>(null);
  const [nicknameDraft, setNicknameDraft] = useState("");

  const flash = (msg: string) => {
    setNotice(msg);
    setTimeout(() => setNotice(null), 3000);
  };

  const refreshSnapshot = useCallback(async () => {
    try {
      const s = await netApi.getSnapshot();
      setSnapshot(s);
    } finally {
      setLoadingSnap(false);
    }
  }, []);

  useEffect(() => {
    refreshSnapshot();
    netApi.listSpeedTests().then(setHistory).catch(() => {});
    netApi.listDevices().then(setDevices).catch(() => {});
    netApi.listActiveApps().then(setApps).catch(() => {});
    netApi
      .getPlan()
      .then((p) => {
        setPlan(p);
        setPlanDownDraft(p.plan_down_mbps ? String(p.plan_down_mbps) : "");
        setPlanUpDraft(p.plan_up_mbps ? String(p.plan_up_mbps) : "");
      })
      .catch(() => {});

    const timer = setInterval(() => {
      refreshSnapshot();
      netApi.listActiveApps().then(setApps).catch(() => {});
    }, 5000);

    const unlisten = listen<SpeedTestProgress>("net://speedtest-progress", (e) => {
      setProgress(e.payload);
    });

    return () => {
      clearInterval(timer);
      unlisten.then((f) => f()).catch(() => {});
    };
  }, [refreshSnapshot]);

  const handleRunSpeedTest = async () => {
    setTesting(true);
    setTestError(null);
    setProgress({ phase: "Starting…", percent: 5, current_mbps: null });
    try {
      const rec = await netApi.runSpeedTest();
      setHistory((prev) => [rec, ...prev].slice(0, 20));
      refreshSnapshot();
    } catch (err) {
      setTestError(err instanceof Error ? err.message : String(err));
    } finally {
      setTesting(false);
      setProgress(null);
    }
  };

  const handleSavePlan = async () => {
    const next: NetPlan = {
      plan_down_mbps: planDownDraft ? Number(planDownDraft) : null,
      plan_up_mbps: planUpDraft ? Number(planUpDraft) : null,
    };
    const saved = await netApi.setPlan(next);
    setPlan(saved);
    flash("Saved internet plan speed.");
    refreshSnapshot();
  };

  const handleScanDevices = async () => {
    setScanning(true);
    try {
      const list = await netApi.scanDevices();
      setDevices(list);
      flash(`Found ${list.length} device${list.length === 1 ? "" : "s"} on your network.`);
    } catch (err) {
      flash(err instanceof Error ? err.message : "Device scan failed.");
    } finally {
      setScanning(false);
    }
  };

  const handleSaveNickname = async (mac: string) => {
    await netApi.setDeviceNickname(mac, nicknameDraft);
    setEditingMac(null);
    const list = await netApi.listDevices();
    setDevices(list);
  };

  const statusColor =
    snapshot?.overall_status === "great"
      ? "var(--ok)"
      : snapshot?.overall_status === "fair"
      ? "var(--warn)"
      : "var(--danger)";

  const statusBg =
    snapshot?.overall_status === "great"
      ? "var(--ok-soft)"
      : snapshot?.overall_status === "fair"
      ? "var(--warn-soft)"
      : "var(--danger-soft)";

  const latestTest = history[0] ?? null;
  const planPct =
    latestTest && plan.plan_down_mbps && plan.plan_down_mbps > 0
      ? Math.min(120, Math.round((latestTest.download_mbps / plan.plan_down_mbps) * 100))
      : null;

  return (
    <div className="max-w-5xl mx-auto p-6 space-y-5">
      {/* Header */}
      <div className="flex items-center justify-between flex-wrap gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Network</h1>
          <p className="text-sm mt-1" style={{ color: "var(--text-secondary)" }}>
            Plain-English network health, Wi-Fi & Ethernet diagnostics, speed test, and connected devices.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={refreshSnapshot}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border cursor-pointer"
            style={{
              background: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loadingSnap ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            onClick={async () => {
              const msg = await netApi.flushDns().catch((e) => String(e));
              flash(msg);
            }}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border cursor-pointer"
            style={{
              background: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <Sparkles className="w-3.5 h-3.5" />
            Flush DNS
          </button>
          <button
            onClick={async () => {
              await netApi.copySupportSummary();
              flash("Copied plain-English support summary to clipboard.");
            }}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium text-white cursor-pointer"
            style={{ background: "var(--accent)" }}
          >
            <ClipboardCopy className="w-3.5 h-3.5" />
            Copy Report
          </button>
        </div>
      </div>

      {notice && (
        <div
          className="rounded-xl px-4 py-2.5 text-xs border"
          style={{
            background: "var(--accent-soft)",
            borderColor: "var(--accent)",
          }}
        >
          {notice}
        </div>
      )}

      {/* Health Hero Card */}
      {snapshot && (
        <section
          className="rounded-xl p-5 border space-y-4"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex items-start justify-between flex-wrap gap-4">
            <div className="flex items-start gap-3">
              <div
                className="w-10 h-10 rounded-xl flex items-center justify-center shrink-0"
                style={{ background: statusBg, color: statusColor }}
              >
                {snapshot.connection_type === "ethernet" ? (
                  <Cable className="w-5 h-5" />
                ) : snapshot.connection_type === "wifi" ? (
                  <Wifi className="w-5 h-5" />
                ) : (
                  <WifiOff className="w-5 h-5" />
                )}
              </div>
              <div>
                <div className="flex items-center gap-2 flex-wrap">
                  <span className="text-base font-semibold">
                    {snapshot.connection_type === "ethernet"
                      ? "Wired Ethernet"
                      : snapshot.connection_type === "wifi"
                      ? `Wi-Fi${snapshot.wifi_ssid ? ` • ${snapshot.wifi_ssid}` : ""}`
                      : "Disconnected"}
                  </span>
                  {snapshot.link_speed_mbps && (
                    <span
                      className="px-2 py-0.5 rounded-full text-[11px] font-medium border"
                      style={{
                        background: "var(--bg-elevated)",
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      {snapshot.link_speed_mbps >= 1000
                        ? `${(snapshot.link_speed_mbps / 1000).toFixed(1)} Gbps link`
                        : `${snapshot.link_speed_mbps} Mbps link`}
                    </span>
                  )}
                  {snapshot.wifi_signal_pct !== null && (
                    <span
                      className="px-2 py-0.5 rounded-full text-[11px] font-medium border"
                      style={{
                        background: "var(--bg-elevated)",
                        borderColor: "var(--border-subtle)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      Signal {snapshot.wifi_signal_pct}%
                      {snapshot.wifi_band ? ` • ${snapshot.wifi_band}` : ""}
                    </span>
                  )}
                </div>
                <p className="text-sm mt-1" style={{ color: statusColor }}>
                  {snapshot.overall_summary}
                </p>
              </div>
            </div>

            <div className="flex items-center gap-4 text-xs">
              <div className="text-right">
                <div style={{ color: "var(--text-muted)" }}>Live Down</div>
                <div className="text-sm font-semibold font-mono">
                  {snapshot.live_down_mbps.toFixed(1)} Mbps
                </div>
              </div>
              <div className="text-right">
                <div style={{ color: "var(--text-muted)" }}>Live Up</div>
                <div className="text-sm font-semibold font-mono">
                  {snapshot.live_up_mbps.toFixed(1)} Mbps
                </div>
              </div>
            </div>
          </div>

          {/* Quick Metrics Strip */}
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 pt-2 border-t" style={{ borderColor: "var(--border-subtle)" }}>
            <div className="rounded-lg p-3" style={{ background: "var(--bg-elevated)" }}>
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                Router Ping
              </div>
              <div className="text-sm font-semibold font-mono mt-0.5">
                {snapshot.router_ping_ms !== null ? `${snapshot.router_ping_ms} ms` : "—"}
              </div>
            </div>
            <div className="rounded-lg p-3" style={{ background: "var(--bg-elevated)" }}>
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                Internet Ping
              </div>
              <div className="text-sm font-semibold font-mono mt-0.5">
                {snapshot.internet_ping_ms !== null ? `${snapshot.internet_ping_ms} ms` : "—"}
              </div>
            </div>
            <div className="rounded-lg p-3" style={{ background: "var(--bg-elevated)" }}>
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                Packet Loss / Jitter
              </div>
              <div className="text-sm font-semibold font-mono mt-0.5">
                {snapshot.packet_loss_pct}% /{" "}
                {snapshot.jitter_ms !== null ? `${snapshot.jitter_ms} ms` : "—"}
              </div>
            </div>
            <div className="rounded-lg p-3" style={{ background: "var(--bg-elevated)" }}>
              <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                DNS Lookup
              </div>
              <div className="text-sm font-semibold font-mono mt-0.5">
                {snapshot.dns_ms !== null ? `${snapshot.dns_ms} ms` : "—"}
              </div>
            </div>
          </div>
        </section>
      )}

      {/* Why Is It Slow? Diagnostic Advisor */}
      {snapshot && snapshot.diagnostics.length > 0 && (
        <section
          className="rounded-xl p-5 border space-y-3"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold">
              Why Is It Slow? — Connection Diagnostics
            </h2>
            <span className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              Checks {snapshot.connection_type === "ethernet" ? "Ethernet cable, router & ISP" : "Wi-Fi signal, band, router & ISP"}
            </span>
          </div>
          <div className="space-y-2.5">
            {snapshot.diagnostics.map((d, idx) => {
              const Icon =
                d.severity === "ok"
                  ? CheckCircle2
                  : d.severity === "warn"
                  ? AlertTriangle
                  : ShieldAlert;
              const col =
                d.severity === "ok"
                  ? "var(--ok)"
                  : d.severity === "warn"
                  ? "var(--warn)"
                  : "var(--danger)";
              const bg =
                d.severity === "ok"
                  ? "var(--ok-soft)"
                  : d.severity === "warn"
                  ? "var(--warn-soft)"
                  : "var(--danger-soft)";
              return (
                <div
                  key={idx}
                  className="rounded-xl p-3.5 border flex items-start gap-3"
                  style={{ background: bg, borderColor: col }}
                >
                  <Icon className="w-4 h-4 shrink-0 mt-0.5" style={{ color: col }} />
                  <div className="space-y-1 text-xs">
                    <div className="font-semibold text-sm">{d.title}</div>
                    <div style={{ color: "var(--text-primary)" }}>{d.explanation}</div>
                    <div style={{ color: "var(--text-secondary)" }}>
                      <strong>Tip:</strong> {d.tip}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Sub-tabs */}
      <div
        className="inline-flex gap-1 p-1 rounded-xl border"
        style={{
          background: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        {(
          [
            { id: "speed", label: "Speed Test & Plan", icon: Gauge },
            { id: "apps", label: `Active Apps (${apps.length})`, icon: Activity },
            { id: "devices", label: `Devices (${devices.length})`, icon: Router },
          ] as { id: NetTab; label: string; icon: typeof Gauge }[]
        ).map((t) => {
          const Icon = t.icon;
          const active = tab === t.id;
          return (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer transition-colors"
              style={{
                background: active ? "var(--accent)" : "transparent",
                color: active ? "#fff" : "var(--text-secondary)",
              }}
            >
              <Icon className="w-3.5 h-3.5" />
              {t.label}
            </button>
          );
        })}
      </div>

      {/* TAB 1: Speed Test & Plan */}
      {tab === "speed" && (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <section
            className="rounded-xl p-5 border space-y-4"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold">Internet Speed Test</h3>
              <button
                onClick={handleRunSpeedTest}
                disabled={testing}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-medium text-white cursor-pointer disabled:opacity-50"
                style={{ background: "var(--accent)" }}
              >
                <Gauge className="w-3.5 h-3.5" />
                {testing ? "Testing…" : "Run Speed Test"}
              </button>
            </div>

            {progress && (
              <div className="space-y-1.5">
                <div className="flex justify-between text-xs" style={{ color: "var(--text-secondary)" }}>
                  <span>{progress.phase}</span>
                  <span>{progress.percent}%</span>
                </div>
                <div className="w-full h-2 rounded-full overflow-hidden" style={{ background: "var(--bg-elevated)" }}>
                  <div
                    className="h-full transition-all"
                    style={{ width: `${progress.percent}%`, background: "var(--accent)" }}
                  />
                </div>
              </div>
            )}

            {testError && (
              <p className="text-xs" style={{ color: "var(--danger)" }}>
                {testError}
              </p>
            )}

            {latestTest ? (
              <div className="grid grid-cols-3 gap-3">
                <div className="rounded-lg p-3 text-center" style={{ background: "var(--bg-elevated)" }}>
                  <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                    Download
                  </div>
                  <div className="text-xl font-bold font-mono mt-0.5">
                    {latestTest.download_mbps.toFixed(1)}
                  </div>
                  <div className="text-[10px]" style={{ color: "var(--text-muted)" }}>
                    Mbps
                  </div>
                </div>
                <div className="rounded-lg p-3 text-center" style={{ background: "var(--bg-elevated)" }}>
                  <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                    Upload
                  </div>
                  <div className="text-xl font-bold font-mono mt-0.5">
                    {latestTest.upload_mbps.toFixed(1)}
                  </div>
                  <div className="text-[10px]" style={{ color: "var(--text-muted)" }}>
                    Mbps
                  </div>
                </div>
                <div className="rounded-lg p-3 text-center" style={{ background: "var(--bg-elevated)" }}>
                  <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                    Ping
                  </div>
                  <div className="text-xl font-bold font-mono mt-0.5">
                    {latestTest.ping_ms.toFixed(0)}
                  </div>
                  <div className="text-[10px]" style={{ color: "var(--text-muted)" }}>
                    ms
                  </div>
                </div>
              </div>
            ) : (
              <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                Run a speed test to measure your real download, upload, and latency.
              </p>
            )}

            {/* Paid Plan Comparison */}
            <div className="pt-3 border-t space-y-2.5" style={{ borderColor: "var(--border-subtle)" }}>
              <div className="text-xs font-semibold">My Internet Plan (Optional)</div>
              <div className="flex items-center gap-2 min-w-0">
                <input
                  type="number"
                  placeholder="Down Mbps"
                  value={planDownDraft}
                  onChange={(e) => setPlanDownDraft(e.target.value)}
                  className="flex-1 min-w-0 px-2.5 py-1.5 rounded-lg border text-xs"
                  style={{
                    background: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-primary)",
                  }}
                />
                <input
                  type="number"
                  placeholder="Up Mbps"
                  value={planUpDraft}
                  onChange={(e) => setPlanUpDraft(e.target.value)}
                  className="flex-1 min-w-0 px-2.5 py-1.5 rounded-lg border text-xs"
                  style={{
                    background: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                    color: "var(--text-primary)",
                  }}
                />
                <button
                  onClick={handleSavePlan}
                  className="shrink-0 px-3 py-1.5 rounded-lg text-xs font-medium border cursor-pointer"
                  style={{
                    background: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  Save
                </button>
              </div>
              {planPct !== null && (
                <div className="space-y-1">
                  <div className="flex justify-between text-xs">
                    <span style={{ color: "var(--text-secondary)" }}>
                      Getting <strong>{planPct}%</strong> of your paid download speed
                    </span>
                  </div>
                  <div className="w-full h-2 rounded-full overflow-hidden" style={{ background: "var(--bg-elevated)" }}>
                    <div
                      className="h-full"
                      style={{
                        width: `${Math.min(100, planPct)}%`,
                        background: planPct >= 75 ? "var(--ok)" : planPct >= 50 ? "var(--warn)" : "var(--danger)",
                      }}
                    />
                  </div>
                </div>
              )}
            </div>
          </section>

          {/* Speed Test History */}
          <section
            className="rounded-xl p-5 border space-y-3"
            style={{
              background: "var(--bg-surface)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <h3 className="text-sm font-semibold">Recent Speed Tests</h3>
            {history.length === 0 ? (
              <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                No speed tests recorded yet.
              </p>
            ) : (
              <div className="space-y-2 max-h-72 overflow-y-auto">
                {history.map((h) => (
                  <div
                    key={h.id}
                    className="flex items-center justify-between px-3 py-2 rounded-lg text-xs"
                    style={{ background: "var(--bg-elevated)" }}
                  >
                    <div>
                      <div className="font-mono font-semibold">
                        ↓ {h.download_mbps.toFixed(1)} Mbps • ↑ {h.upload_mbps.toFixed(1)} Mbps
                      </div>
                      <div className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                        {new Date(h.created_at).toLocaleString()} • {h.connection_type}
                      </div>
                    </div>
                    <span className="font-mono text-[11px]" style={{ color: "var(--text-secondary)" }}>
                      {h.ping_ms.toFixed(0)} ms
                    </span>
                  </div>
                ))}
              </div>
            )}
          </section>
        </div>
      )}

      {/* TAB 2: Active Apps */}
      {tab === "apps" && (
        <section
          className="rounded-xl p-5 border space-y-3"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-semibold">Apps Using Your Network Right Now</h3>
              <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                Apps on this PC currently holding active internet connections.
              </p>
            </div>
          </div>
          {apps.length === 0 ? (
            <p className="text-xs" style={{ color: "var(--text-muted)" }}>
              No active network connections detected.
            </p>
          ) : (
            <div className="space-y-1.5">
              {apps.map((a) => (
                <div
                  key={a.name}
                  className="flex items-center justify-between px-3 py-2 rounded-lg text-xs"
                  style={{ background: "var(--bg-elevated)" }}
                >
                  <div className="flex items-center gap-2 font-medium">
                    <Laptop className="w-3.5 h-3.5" style={{ color: "var(--accent)" }} />
                    {a.name}
                  </div>
                  <div className="flex items-center gap-3 font-mono" style={{ color: "var(--text-secondary)" }}>
                    <span>{a.established} active</span>
                    <span style={{ color: "var(--text-muted)" }}>
                      ({a.total_connections} total)
                    </span>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      )}

      {/* TAB 3: Devices on Network */}
      {tab === "devices" && (
        <section
          className="rounded-xl p-5 border space-y-4"
          style={{
            background: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between flex-wrap gap-2">
            <div>
              <h3 className="text-sm font-semibold">Devices on Your Network</h3>
              <p className="text-xs" style={{ color: "var(--text-muted)" }}>
                Click any device to give it a friendly nickname (e.g. "Living Room TV").
              </p>
            </div>
            <button
              onClick={handleScanDevices}
              disabled={scanning}
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-medium text-white cursor-pointer disabled:opacity-50"
              style={{ background: "var(--accent)" }}
            >
              <RefreshCw className={`w-3.5 h-3.5 ${scanning ? "animate-spin" : ""}`} />
              {scanning ? "Scanning…" : "Scan Network"}
            </button>
          </div>

          {devices.length === 0 ? (
            <p className="text-xs" style={{ color: "var(--text-muted)" }}>
              Click "Scan Network" to discover phones, TVs, laptops, and smart devices on your router.
            </p>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              {devices.map((d) => (
                <div
                  key={d.mac}
                  className="rounded-xl p-3.5 border flex items-start justify-between gap-3"
                  style={{
                    background: "var(--bg-elevated)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    {editingMac === d.mac ? (
                      <div className="flex items-center gap-1.5">
                        <input
                          autoFocus
                          type="text"
                          value={nicknameDraft}
                          onChange={(e) => setNicknameDraft(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") handleSaveNickname(d.mac);
                            if (e.key === "Escape") setEditingMac(null);
                          }}
                          placeholder="Device nickname"
                          className="flex-1 px-2 py-1 rounded border text-xs"
                          style={{
                            background: "var(--bg-surface)",
                            borderColor: "var(--accent)",
                            color: "var(--text-primary)",
                          }}
                        />
                        <button
                          onClick={() => handleSaveNickname(d.mac)}
                          className="px-2 py-1 rounded text-xs text-white cursor-pointer"
                          style={{ background: "var(--accent)" }}
                        >
                          Save
                        </button>
                      </div>
                    ) : (
                      <div className="flex items-center gap-2">
                        <button
                          onClick={() => {
                            setEditingMac(d.mac);
                            setNicknameDraft(d.nickname || "");
                          }}
                          className="text-sm font-semibold truncate hover:underline cursor-pointer text-left"
                          title="Click to rename"
                        >
                          {d.nickname || d.hostname || d.vendor}
                        </button>
                        {d.is_new && (
                          <span
                            className="px-1.5 py-0.5 rounded text-[10px] font-semibold"
                            style={{
                              background: "var(--warn-soft)",
                              color: "var(--warn)",
                            }}
                          >
                            New
                          </span>
                        )}
                      </div>
                    )}
                    <div className="text-xs font-mono" style={{ color: "var(--text-secondary)" }}>
                      {d.ip} • {d.vendor}
                    </div>
                    <div className="text-[11px] font-mono" style={{ color: "var(--text-muted)" }}>
                      {d.mac}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
