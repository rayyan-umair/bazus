// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / format
//  Numbers and times, the way a person says them.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { source } from "#source";
import type { Confidence, Moment } from "./api/types";

const timeZone = source.timeZone;
const clockFormat = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", timeZone });
const dayFormat = new Intl.DateTimeFormat("en-GB", { weekday: "long", timeZone });
const dateFormat = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long", timeZone });
const dayKey = new Intl.DateTimeFormat("en-CA", { timeZone });

const DAY = 86_400_000;

export const clock = (at: Moment) => clockFormat.format(at);

/** The calendar day in the PC's own time, for telling days apart. */
export const calendarDay = (at: Moment) => dayKey.format(at);

/** "Today", "Yesterday", "Thursday", "3 March". */
export function day(at: Moment, now: Moment): string {
  const key = calendarDay(at);
  // Compare calendar days, not hours. Otherwise one Tuesday would carry two
  // names, depending on the time of day somebody looks.
  const back = [0, 1, 2, 3, 4, 5, 6].find((n) => calendarDay(now - n * DAY) === key);
  if (back === undefined) return dateFormat.format(at);
  return back === 0 ? "Today" : back === 1 ? "Yesterday" : dayFormat.format(at);
}

const hourParts = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", hourCycle: "h23", timeZone });

/** 0 for midnight, 47 for half past eleven at night, in the PC's own time. */
export function halfHourOfDay(at: Moment): number {
  const [hour = 0, minute = 0] = hourParts.format(at).split(":").map(Number);
  return hour * 2 + (minute >= 30 ? 1 : 0);
}

/** Only a time for today, because that is where people look first. */
export function when(at: Moment, now: Moment): string {
  const name = day(at, now);
  return name === "Today" ? clock(at) : name;
}

export const moment = (at: Moment, now: Moment) => `${day(at, now)}, ${clock(at)}`;

export function memory(megabytes: number): string {
  return megabytes >= 1000 ? `${(megabytes / 1000).toFixed(1)} GB` : `${Math.round(megabytes)} MB`;
}

export const speed = (megabytes: number) => (megabytes < 0.05 ? "0" : `${megabytes.toFixed(1)} MB/s`);

/** "Ledger.exe" is a file. "Ledger" is an app. */
export const appName = (file: string) => file.replace(/\.exe$/i, "");

export const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

const NUMBERS = ["No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine"];
export const numberWord = (n: number) => NUMBERS[n] ?? String(n);

export const sureness: Record<Confidence, string> = {
  likely: "Likely cause",
  possible: "Possible cause",
  unknown: "Not enough evidence",
};

/** A length of time, in the largest unit that fits: "3 days", "5 hours". */
export function gap(milliseconds: number): string {
  const minutes = Math.max(Math.round(milliseconds / 60_000), 1);
  if (minutes < 60) return count(minutes, "minute");
  const hours = Math.round(minutes / 60);
  if (hours < 48) return count(hours, "hour");
  return count(Math.round(hours / 24), "day");
}

/** A short day name that fits beside a chart: "Today", "Yest.", "Mon". */
export function shortDay(at: Moment, now: Moment): string {
  const name = day(at, now);
  if (name === "Today") return name;
  if (name === "Yesterday") return "Yest.";
  return /^\d/.test(name) ? name : name.slice(0, 3);
}

/** For the middle of a sentence: "since today, 14:06", but "since Thursday" and "since 2 March". */
export const midSentence = (text: string) => text.replace(/^(Today|Yesterday)\b/, (word) => word.toLowerCase());
