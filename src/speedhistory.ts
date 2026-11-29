import { strings } from "./i18n";
import type { SpeedTest } from "./types";

const DAYS = 7;
const SLOW_RATIO = 0.7;

interface Day {
  start: number;
  download: number;
  upload: number;
  tests: number;
}

function startOfDay(at: number) {
  const day = new Date(at);
  return new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime();
}

export function dailyAverages(tests: SpeedTest[], now = Date.now()): Day[] {
  const today = new Date(startOfDay(now));
  return Array.from({ length: DAYS }, (_, index) => {
    const start = new Date(today.getFullYear(), today.getMonth(), today.getDate() - index).getTime();
    const own = tests.filter((test) => startOfDay(test.at) === start);
    const average = (pick: (test: SpeedTest) => number) => (own.length ? own.reduce((sum, test) => sum + pick(test), 0) / own.length : 0);
    return { start, download: average((test) => test.download), upload: average((test) => test.upload), tests: own.length };
  });
}

function mbps(value: number) {
  return value.toFixed(1);
}

export function renderSpeedDays(host: HTMLElement, tests: SpeedTest[], language: string) {
  const t = strings(language);
  const days = dailyAverages(tests);
  const measured = days.filter((day) => day.tests > 0);
  if (!measured.length) {
    const empty = document.createElement("p");
    empty.className = "speed-empty";
    empty.textContent = t.speedEmpty;
    host.replaceChildren(empty);
    return;
  }
  const top = Math.max(...measured.map((day) => day.download), 0.1);
  const week = tests.filter((test) => test.at >= days[DAYS - 1].start);
  const weekDown = week.reduce((sum, test) => sum + test.download, 0) / week.length;
  const weekUp = week.reduce((sum, test) => sum + test.upload, 0) / week.length;

  const rows = days.map((day, index) => {
    const row = document.createElement("div");
    row.className = "speed-day";
    const label = document.createElement("span");
    label.className = "speed-label";
    label.textContent = index === 0 ? t.todayWord : new Date(day.start).toLocaleDateString(language, { weekday: "short", day: "numeric" });
    const track = document.createElement("span");
    track.className = "speed-track";
    const bar = document.createElement("i");
    bar.style.width = day.tests ? `${Math.max(3, (day.download / top) * 100)}%` : "0";
    if (day.tests && day.download < weekDown * SLOW_RATIO) bar.className = "slow";
    track.append(bar);
    const values = document.createElement("span");
    values.className = "speed-values num";
    values.textContent = day.tests ? `↓ ${mbps(day.download)}  ↑ ${mbps(day.upload)}` : "–";
    const count = document.createElement("span");
    count.className = "speed-count";
    count.textContent = day.tests ? t.tests(day.tests) : "";
    row.append(label, track, values, count);
    return row;
  });

  const summary = document.createElement("p");
  summary.className = "speed-summary";
  const strong = document.createElement("b");
  strong.textContent = `↓ ${mbps(weekDown)}  ↑ ${mbps(weekUp)} Mbps`;
  summary.append(`${t.weekAverage} `, strong);
  const today = days[0];
  if (today.tests && measured.length > 1 && weekDown > 0) {
    summary.append(` · ${t.todayVsWeek(Math.round(((today.download - weekDown) / weekDown) * 100))}`);
  }
  host.replaceChildren(...rows, summary);
}
