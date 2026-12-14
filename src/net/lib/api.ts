import { invoke } from "@tauri-apps/api/core";

export interface DiagnosticItem {
  severity: "ok" | "warn" | "bad";
  title: string;
  explanation: string;
  tip: string;
}

export interface NetworkSnapshot {
  connection_type: "ethernet" | "wifi" | "disconnected";
  adapter_name: string;
  ipv4: string | null;
  gateway: string | null;
  link_speed_mbps: number | null;
  wifi_ssid: string | null;
  wifi_signal_pct: number | null;
  wifi_band: string | null;
  router_ping_ms: number | null;
  internet_ping_ms: number | null;
  jitter_ms: number | null;
  packet_loss_pct: number;
  dns_ms: number | null;
  live_down_mbps: number;
  live_up_mbps: number;
  overall_status: "great" | "fair" | "poor" | "offline";
  overall_summary: string;
  diagnostics: DiagnosticItem[];
}

export interface SpeedTestRecord {
  id: number;
  created_at: string;
  download_mbps: number;
  upload_mbps: number;
  ping_ms: number;
  jitter_ms: number;
  connection_type: string;
  link_speed_mbps: number | null;
  plan_down_mbps: number | null;
}

export interface SpeedTestProgress {
  phase: string;
  percent: number;
  current_mbps: number | null;
}

export interface NetworkDevice {
  mac: string;
  ip: string;
  hostname: string;
  vendor: string;
  nickname: string;
  first_seen: string;
  last_seen: string;
  is_new: boolean;
}

export interface ActiveNetApp {
  name: string;
  established: number;
  total_connections: number;
}

export interface NetPlan {
  plan_down_mbps: number | null;
  plan_up_mbps: number | null;
}

export const netApi = {
  getSnapshot: () => invoke<NetworkSnapshot>("net_get_snapshot"),
  runSpeedTest: () => invoke<SpeedTestRecord>("net_run_speed_test"),
  listSpeedTests: () => invoke<SpeedTestRecord[]>("net_list_speed_tests"),
  scanDevices: () => invoke<NetworkDevice[]>("net_scan_devices"),
  listDevices: () => invoke<NetworkDevice[]>("net_list_devices"),
  setDeviceNickname: (mac: string, nickname: string) =>
    invoke<void>("net_set_device_nickname", { mac, nickname }),
  listActiveApps: () => invoke<ActiveNetApp[]>("net_list_active_apps"),
  getPlan: () => invoke<NetPlan>("net_get_plan"),
  setPlan: (plan: NetPlan) => invoke<NetPlan>("net_set_plan", { plan }),
  flushDns: () => invoke<string>("net_flush_dns"),
  copySupportSummary: () => invoke<string>("net_copy_support_summary"),
};
