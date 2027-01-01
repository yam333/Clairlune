-- Solving a puzzle cube, sitting down: twist, twist, a think, and at last
-- every sticker matches.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop
local COLORS = { r = P.red, b = P.brass, p = P.purple, w = P.white }

-- The face of the cube, 3 x 3 stickers of 2 px, its top left at (x, y).
-- All of one colour, lines between them show what it is.
local function face(c, x, y, stickers)
  c.rect(x - 1, y - 1, 8, 8, P.ink)
  for i = 0, 8 do
    c.rect(x + (i % 3) * 2, y + (i // 3) * 2, 2, 2, COLORS[stickers:sub(i + 1, i + 1)])
  end
  if not stickers:find("[^b]") then
    for i = 0, 8 do c.px(x + (i % 3) * 2 + 1, y + (i // 3) * 2 + 1, P.wood) end
    c.px(x, y, P.spark)
  end
end
-- Mid-turn: the side layer seen edge on.
local function turning(c, x, y, stickers)
  face(c, x, y, stickers)
  c.rect(x + 7, y, 1, 6, P.metal_dark)
  c.rect(x + 4, y - 2, 3, 1, P.ink)
end
local function hold(ms, stickers, turn, o)
  o = o or {}
  o.sit = true
  o.eyes = o.eyes or "focus"
  o.arm_l = { 4, turn and 2 or 3 }
  o.arm_r = { -5, turn and 1 or 3 }
  o.extra = function(c, a)
    (turn and turning or face)(c, a.origin[1] - 3, a.origin[2] - 7, stickers)
  end
  return f(ms, o)
end
local function up(ms, o)
  o.sit = true
  o.eyes = "happy"
  o.arm_r = { 1, -6 }
  o.extra = function(c, a) face(c, a.hand_r[1] - 2, a.hand_r[2] - 7, "bbbbbbbbb") end
  return f(ms, o)
end
return clawd.sheet({
  { "twist", {
    hold(260, "rbpwrbbpw", false), hold(120, "rbpwrbbpw", true),
    hold(260, "rbwwrpbpb", false), hold(120, "rbwwrpbpb", true),
    hold(260, "wbrbrpwpb", false), hold(120, "wbrbrpwpb", true),
    hold(260, "bbrwrpppb", false), hold(120, "bbrwrpppb", true),
  } },
  { "think", {
    hold(800, "bbrwrpppb", false, { eyes = "up" }),
    hold(600, "bbrwrpppb", false, { eyes = "left" }),
    hold(160, "bbrwrpppb", false, { eyes = "closed" }),
  } },
  -- One-shot: a last quick run of turns, and it's done.
  { "solved", {
    hold(110, "bbrbrpbpb", true), hold(110, "bbrbbpbpb", false), hold(110, "bbbbbpbbb", true),
    hold(300, "bbbbbbbbb", false, { eyes = "open" }),
    up(280, {}), up(280, { lift = 1, arm_l = "up" }), up(280, { arm_l = "up" }),
    up(280, { lift = 1, arm_l = "up" }), up(280, {}),
  } },
}, { 28, 24, 11, 23 })
