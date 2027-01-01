-- Keeping a hula hoop going: round and round, then faster and higher, and
-- now and then it drops about the feet.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop
local STEPS = 8

-- One half of the hoop, the back (drawn behind the body) or the front:
-- `cx, cy` its middle, `tilt` how many px its right side hangs down, `turn`
-- how far round its stripes are.
local function half_hoop(c, cx, cy, tilt, turn, front)
  for a = 0, 354, 6 do
    local r = math.rad(a)
    local s = math.sin(r)
    if (s >= 0) == front then
      local x = math.floor(cx + math.cos(r) * 12 + 0.5)
      local y = math.floor(cy + s * 2.4 + tilt * math.cos(r) + 0.5)
      c.px(x, y, (a / 360 + turn) * 6 % 1 < 0.3 and P.brass or P.red)
      c.px(x, y + 1, P.red_dark)
    end
  end
end
local function hoop(ms, i, up, o)
  o = o or {}
  local r = 2 * math.pi * i / STEPS
  local dx, tilt = 2 * math.cos(r), 1.4 * math.sin(r)
  local cy = function(oy) return oy - 5 - up end
  o.lean = math.floor(-1.4 * math.cos(r) + 0.5)
  o.under = function(c, ox, oy) half_hoop(c, ox + dx, cy(oy), tilt, i / STEPS, false) end
  o.extra = function(c, a) half_hoop(c, a.origin[1] + dx, cy(a.origin[2]), tilt, i / STEPS, true) end
  return f(ms, o)
end
local function round(ms, up, eyes, arms)
  local out = {}
  for i = 0, STEPS - 1 do
    out[#out + 1] = hoop(ms, i, up, { eyes = eyes, arm_l = arms, arm_r = arms, wiggle = i % 4 < 2 })
  end
  return out
end
-- Lying round the feet.
local function dropped(ms, h, o)
  o.under = function(c, ox, oy) half_hoop(c, ox, oy - 2 - h, 0, 0, false) end
  o.extra = function(c, a) half_hoop(c, a.origin[1], a.origin[2] - 2 - h, 0, 0, true) end
  return f(ms, o)
end
return clawd.sheet({
  { "spin", round(95, 0, "open", "out") },
  { "fast", round(65, 2, "happy", "up") },
  -- One-shot: down it goes, a look at it, and up again.
  { "drop", {
    dropped(110, 2, { eyes = "open", arm_l = "out", arm_r = "out" }),
    dropped(450, 0, { eyes = "focus", arm_l = "out", arm_r = "out" }),
    dropped(300, 0, { eyes = "closed" }),
    dropped(300, 0, { eyes = "happy", crouch = 2, arm_l = { -2, 3 }, arm_r = { 2, 3 } }),
    dropped(220, 2, { eyes = "happy", crouch = 1, arm_l = { -3, 2 }, arm_r = { 3, 2 } }),
  } },
}, { 30, 22, 14, 20 })
