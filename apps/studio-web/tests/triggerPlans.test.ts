import { expect, test } from "bun:test";
import {
  initial,
  summary,
  timeZoneOptions,
  validate,
  type SchedulePlan,
  type WebhookPlan,
} from "../src/triggerPlans";

test("webhook paths and secret references remain separate from active authentication", () => {
  const plan = initial("webhook", "/reviews/new") as WebhookPlan;
  expect(validate(plan)).toBe("");
  expect(validate(plan, [plan.path])).toContain("already");
  for (const path of [
    "https://example.org/a",
    "/a?key=abc",
    "/a#secret",
    "/../a",
    "//host",
    "/a/",
    "/a%2Fb",
    "/a//b",
  ])
    expect(validate({ ...plan, path })).toBeTruthy();
  for (const auth of ["bearer", "hmac", "header"] as const) {
    for (const reference of [
      "",
      "plaintext",
      "env:two words",
      "env:../name",
      "env:NAME\n",
    ])
      expect(validate({ ...plan, auth, reference })).toBeTruthy();
    expect(validate({ ...plan, auth, reference: "env:REVIEW_KEY" })).toBe("");
  }
  expect(
    validate({
      ...plan,
      auth: "header",
      reference: "env:HEADER_KEY",
      header: "Authorization",
    }),
  ).toBeTruthy();
});
test("clock schedules validate time zone, weekday and day of month", () => {
  const p = initial("cron") as SchedulePlan;
  expect(validate(p)).toBe("");
  expect(validate({ ...p, time: "24:15" })).toBeTruthy();
  expect(validate({ ...p, zone: "invalid/zone" })).toBeTruthy();
  expect(validate({ ...p, mode: "weekly", day: "8" })).toBeTruthy();
  expect(validate({ ...p, mode: "monthly", day: "32" })).toBeTruthy();
  expect(
    summary({ ...p, mode: "weekly", day: "3", zone: "Asia/Kolkata" }),
  ).toBe("Wednesday at 09:00 Asia/Kolkata");
  expect(validate({ ...p, mode: "cron", expression: "0 */5 * * * *" })).toBe(
    "",
  );
  expect(
    validate({ ...p, mode: "cron", expression: "0 60 * * * *" }),
  ).toBeTruthy();
});
test("elapsed intervals use a first run distinct from a completion delay", () => {
  const p: SchedulePlan = {
    ...(initial("cron") as SchedulePlan),
    mode: "interval",
    amount: "3",
  };
  expect(validate(p)).toBe("");
  expect(summary(p)).toContain("after one interval");
  expect(summary({ ...p, first: "immediate" })).toContain("at activation");
  for (const amount of ["-1", "0", "1.5", ""])
    expect(validate({ ...p, amount })).toBeTruthy();
  expect(
    validate({ ...p, first: "at", anchor: "2027-02-29T12:00" }),
  ).toBeTruthy();
  expect(validate({ ...p, first: "at", anchor: "2028-02-29T12:00" })).toBe("");
  expect(summary({ ...p, mode: "delay" })).toContain("each completion");
});

test("schedule zones default to UTC and preserve saved aliases", () => {
  const plan = initial("cron") as SchedulePlan;
  expect(plan.zone).toBe("UTC");
  const offered = ["Europe/Paris", "UTC", "America/New_York", "Europe/Paris"];
  expect(timeZoneOptions(plan.zone, offered).values).toEqual([
    "UTC",
    "America/New_York",
    "Europe/Paris",
  ]);
  expect(timeZoneOptions("US/Eastern", offered).values).toContain("US/Eastern");
  expect(timeZoneOptions("US/Eastern", [])).toEqual({
    values: ["UTC", "US/Eastern"],
    limited: true,
  });
  expect(timeZoneOptions("UTC", []).values).toEqual(["UTC"]);
  expect(timeZoneOptions("bad/zone", offered).values).toContain("bad/zone");
  expect(validate({ ...plan, zone: "bad/zone" })).toContain("valid IANA");
  expect(validate({ ...plan, zone: "America/New_York" })).toBe("");
});

import { workflowViews } from "../src/navigation";
test("trigger plans belong to a separate workflow destination", () => {
  expect(
    workflowViews.filter((v) => v.path === "/triggers").map((v) => v.title),
  ).toEqual(["Triggers"]);
  expect(initial("webhook", "/new")).toHaveProperty("path", "/new");
});
