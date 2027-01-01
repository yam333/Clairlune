-- Hunting for treasure in the sand with a metal detector: sweeping it about,
-- a beep, a quick dig, and a gold coin held up to the light.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop

-- Rings of sound from the coil.
local function beep(n)
  return function(c, a)
    local x, y = a.item_tip[1], a.item_tip[2]
    c.px(a.hand_r[1] + 1, a.hand_r[2] - 2, P.spark)
    for i = 1, n do
      c.px(x - 4 - i, y - 1 - i, P.brass); c.px(x + 4 + i, y - 1 - i, P.brass)
      c.px(x - 3 - i, y - 3 - i, P.brass); c.px(x + 3 + i, y - 3 - i, P.brass)
    end
  end
end
-- The heap by the hole, and sand in the air.
local function heap(fly)
  return function(c, ox, oy)
    c.rect(ox + 10, oy - 1, 7, 2, P.brass)
    c.rect(ox + 12, oy - 2, 3, 1, P.brass)
    c.rect(ox + 19, oy, 5, 1, P.wood_dark)
    if fly then
      c.px(ox + 15, oy - 6 - fly, P.brass); c.px(ox + 12, oy - 8 - fly, P.brass)
      c.px(ox + 17, oy - 4 - fly, P.brass)
    end
  end
end
local function sweep(ms, dx, deg, o)
  o = o or {}
  o.eyes = o.eyes or "right"
  o.arm_r = { 2 + dx, 1 }
  o.hold = { "detector", deg }
  return f(ms, o)
end
return clawd.sheet({
  { "sweep", {
    sweep(260, 0, -58), sweep(260, 1, -50), sweep(260, 2, -44, { lift = 1 }),
    sweep(260, 2, -44, { lift = 1 }), sweep(260, 1, -50), sweep(260, 0, -58, { eyes = "focus" }),
  } },
  -- One-shot: something down there.
  { "beep", {
    sweep(180, 1, -50, { eyes = "open", extra = beep(0) }),
    sweep(180, 1, -50, { eyes = "open", extra = beep(1), lift = 1 }),
    sweep(180, 1, -50, { eyes = "open", extra = beep(2), lift = 1 }),
    sweep(180, 1, -50, { eyes = "happy", extra = beep(1) }),
    sweep(180, 1, -50, { eyes = "happy", extra = beep(2), lift = 1 }),
  } },
  { "dig", {
    f(200, { eyes = "focus", crouch = 1, arm_r = { 3, 3 }, hold = { "spade", -40 }, under = heap() }),
    f(160, { eyes = "focus", crouch = 1, arm_r = { 4, 4 }, hold = { "spade", -60 }, under = heap() }),
    f(160, { eyes = "focus", arm_r = { 3, 0 }, hold = { "spade", 40 }, under = heap(0) }),
    f(160, { eyes = "focus", arm_r = { 2, 0 }, hold = { "spade", 60 }, under = heap(2) }),
  } },
  -- One-shot: gold.
  { "gold", {
    f(300, { eyes = "right", arm_r = { 3, -2 }, hold = { "coin" }, under = heap() }),
    f(350, { eyes = "happy", arm_r = { 2, -4 }, hold = { "coin" }, lift = 1, under = heap() }),
    f(350, { eyes = "happy", arm_l = "up", arm_r = { 2, -4 }, hold = { "coin" }, under = heap() }),
    f(350, { eyes = "happy", arm_l = "up", arm_r = { 2, -4 }, hold = { "coin" }, lift = 1, under = heap() }),
    f(350, { eyes = "happy", arm_l = "up", arm_r = { 2, -4 }, hold = { "coin" }, under = heap() }),
  } },
}, { 40, 24, 11, 22 })
