// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / format.test
//  Small mistakes in here would be on every screen.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

import { expect, test, vi } from "vitest";

vi.mock("#source", () => ({ source: { label: null, canTravel: false, timeZone: "UTC" } }));
const { appName, day, gap, halfHourOfDay, memory, midSentence, shortDay, speed, when } = await import("./format");

const NOON = Date.UTC(2026, 2, 9, 12);
const HOUR = 3_600_000;

test("days are named by the calendar, not by 24 hours", () => {
  expect(day(NOON - HOUR, NOON)).toBe("Today");
  expect(day(NOON - 13 * HOUR, NOON)).toBe("Yesterday");
  expect(day(NOON - 72 * HOUR, NOON)).toBe("Friday");
  // Six days ago, before and after noon, is the same Tuesday.
  expect(day(NOON - 6 * 24 * HOUR - 5 * HOUR, NOON)).toBe("Tuesday");
  expect(day(NOON - 6 * 24 * HOUR + 5 * HOUR, NOON)).toBe("Tuesday");
  expect(day(NOON - 30 * 24 * HOUR, NOON)).toBe("7 February");
});

test("today needs no day", () => {
  expect(when(NOON, NOON)).toBe("12:00");
  expect(when(NOON - 24 * HOUR, NOON)).toBe("Yesterday");
});

test("the day is cut into half hours", () => {
  expect(halfHourOfDay(Date.UTC(2026, 2, 9))).toBe(0);
  expect(halfHourOfDay(NOON + HOUR / 2)).toBe(25);
  expect(halfHourOfDay(Date.UTC(2026, 2, 9, 23, 59))).toBe(47);
});

test("sizes and names", () => {
  expect(memory(9200)).toBe("9.2 GB");
  expect(memory(410.4)).toBe("410 MB");
  expect(speed(0.01)).toBe("0");
  expect(appName("Ledger.EXE")).toBe("Ledger");
});

test("lengths of time use the largest unit that fits", () => {
  expect(gap(20_000)).toBe("1 minute");
  expect(gap(45 * 60_000)).toBe("45 minutes");
  expect(gap(5 * HOUR)).toBe("5 hours");
  expect(gap(3 * 24 * HOUR)).toBe("3 days");
});

test("short day names fit beside a chart", () => {
  expect(shortDay(NOON, NOON)).toBe("Today");
  expect(shortDay(NOON - 24 * HOUR, NOON)).toBe("Yest.");
  expect(shortDay(NOON - 72 * HOUR, NOON)).toBe("Fri");
});

test("only relative days lose their capital mid-sentence", () => {
  expect(midSentence("Today, 14:06")).toBe("today, 14:06");
  expect(midSentence("Thursday, 14:06")).toBe("Thursday, 14:06");
  expect(midSentence("2 March, 00:00")).toBe("2 March, 00:00");
});
