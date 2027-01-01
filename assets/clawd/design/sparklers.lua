-- A sparkler in the evening: waved to and fro with the light trailing after
-- it, and round in rings. The burst is the item tip, where sparks come from.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop

-- The light left behind in the air: a few dots along where the tip has been.
local function trail(points)
  return function(c)
    for i, p in ipairs(points) do
      c.px(p[1], p[2], i == 1 and P.spark or P.brass)
      if i == 1 then c.px(p[1] + 1, p[2], P.brass) end
    end
  end
end
-- Tip positions of a wave of the arm, left to right (sheet coordinates).
local WAVE = {
  { { 1, -3 }, 100 }, { { 2, -4 }, 78 }, { { 4, -4 }, 56 }, { { 5, -2 }, 34 },
}
local function at(i) return WAVE[i][1], WAVE[i][2] end
local ORIGIN = { 12, 27 }
local function tip(i)
  local arm, deg = at(i)
  local hx, hy = ORIGIN[1] + 8 + arm[1], ORIGIN[2] - 12 + 4 + arm[2]
  local x, y = clawd.along(hx, hy, deg, 7)
  return { x, y }
end
local function wave(ms, i, before, o)
  o = o or {}
  local arm, deg = at(i)
  o.arm_r = arm
  o.hold = { "sparkler", deg }
  local points = {}
  for _, k in ipairs(before) do points[#points + 1] = tip(k) end
  o.under = trail(points)
  return f(ms, o)
end
-- Round in a ring: the hand still, the sparkler going about it.
local function ring(ms, step, o)
  o = o or {}
  local hx, hy = ORIGIN[1] + 8 + 3, ORIGIN[2] - 12 + 4 - 4
  local deg = 90 - step * 45
  local points = {}
  for k = 1, 5 do
    local x, y = clawd.along(hx, hy, deg + k * 30, 7)
    points[#points + 1] = { x, y }
  end
  o.arm_r = { 3, -4 }
  o.hold = { "sparkler", deg }
  o.under = trail(points)
  return f(ms, o)
end
local rings = {}
for i = 0, 7 do rings[#rings + 1] = ring(95, i, { eyes = "happy", lift = i % 4 < 2 and 1 or 0 }) end
return clawd.sheet({
  { "wave", {
    wave(140, 1, { 2, 3 }, { eyes = "right" }), wave(140, 2, { 1 }, { eyes = "right" }),
    wave(140, 3, { 2, 1 }, { eyes = "right" }), wave(140, 4, { 3, 2 }, { eyes = "right", lift = 1 }),
    wave(140, 3, { 4 }, { eyes = "right", lift = 1 }), wave(140, 2, { 3, 4 }, { eyes = "right" }),
  } },
  { "rings", rings },
  -- One-shot: held high, both arms up.
  { "cheer", {
    wave(260, 2, {}, { eyes = "happy", arm_l = "up" }),
    wave(260, 1, {}, { eyes = "happy", arm_l = "up", wiggle = true, lift = 1 }),
    wave(260, 2, {}, { eyes = "happy", arm_l = "up" }),
    wave(260, 1, {}, { eyes = "happy", arm_l = "up", wiggle = true, lift = 1 }),
  } },
}, { 36, 28, 12, 27 })
