// Polish dates, sizes and durations for the panel.

const pad = (n: number) => String(n).padStart(2, "0");

export function when(ms: number | null | undefined, now = Date.now()): string {
  if (!ms) return "—";
  const d = new Date(ms);
  const t = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(new Date(now)) - day(d)) / 86_400_000);
  if (diff === 0) return `dziś ${t}`;
  if (diff === 1) return `wczoraj ${t}`;
  return `${pad(d.getDate())}.${pad(d.getMonth() + 1)}.${d.getFullYear()} ${t}`;
}

export function date(ms: number | null | undefined): string {
  if (!ms) return "—";
  const d = new Date(ms);
  return `${pad(d.getDate())}.${pad(d.getMonth() + 1)}.${d.getFullYear()}`;
}

export function ago(ms: number | null | undefined, now = Date.now()): string {
  if (!ms) return "—";
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 60) return "przed chwilą";
  if (s < 3600) return `${Math.floor(s / 60)} min temu`;
  if (s < 86_400) return `${Math.floor(s / 3600)} h temu`;
  return `${Math.floor(s / 86_400)} dni temu`;
}

export function duration(ms: number): string {
  const m = Math.floor(ms / 60_000);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h} h ${m % 60} min`;
  return `${Math.floor(h / 24)} dni ${h % 24} h`;
}

export function size(b: number | null | undefined): string {
  if (b == null) return "—";
  if (b < 1024) return `${b} B`;
  if (b < 1024 ** 2) return `${(b / 1024).toFixed(0)} KB`;
  if (b < 1024 ** 3) return `${(b / 1024 ** 2).toFixed(1).replace(".", ",")} MB`;
  return `${(b / 1024 ** 3).toFixed(1).replace(".", ",")} GB`;
}

/** "1 mod", "2 mody", "5 modów". */
export function plural(n: number, one: string, few: string, many: string): string {
  if (n === 1) return `${n} ${one}`;
  const d = n % 10;
  const t = n % 100;
  return `${n} ${d >= 2 && d <= 4 && (t < 12 || t > 14) ? few : many}`;
}

/** IP shortened for the screen (the full one stays in the log file). */
export function shortIp(ip: string): string {
  if (!ip) return "—";
  if (/^\d+\.\d+\.\d+\.\d+$/.test(ip)) return ip.split(".").slice(0, 2).join(".") + ".x.x";
  if (ip.includes(":")) return ip.split(":").slice(0, 2).join(":") + ":…";
  return ip;
}

/** A stable colour square for a nick (as in the launcher). */
export function nickColor(name: string): string {
  const colors = ["#7a8a3a", "#c98a5b", "#b04f8a", "#3b55b0", "#4f6b3a", "#3a7a8a", "#8a3a3a", "#6b4fb0"];
  let h = 0;
  for (const c of name.toLowerCase()) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return colors[h % colors.length];
}
