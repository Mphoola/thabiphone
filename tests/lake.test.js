import { expect, test } from "vitest";

import { dayPart } from "../src/components/screen/lake.js";

test.each([
  [4, "night"],
  [5, "dawn"],
  [8, "day"],
  [16, "day"],
  [17, "dusk"],
  [19, "night"],
])("at %i o'clock it is %s", (hour, part) => {
  expect(dayPart(new Date(2026, 0, 1, hour))).toBe(part);
});
