-- Chopping firewood on a block: the axe goes up, comes down, and the log
-- falls in two. Drawn with the block on the right; the engine mirrors it.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop
local BLOCK = 18 -- px right of the feet: the middle of the block beside them
local TOP = 7 -- the block's top, px over the ground

-- On the block a log (`split` nil), or its halves falling apart (`split` px
-- to either side), then lying on the ground before it.
local function log(split, chips)
  return function(c, ox, oy)
    local x, y = ox + BLOCK, oy - TOP
    if split == nil then
      c.rect(x - 2, y - 6, 5, 7, P.wood)
      c.rect(x - 2, y - 7, 5, 1, P.brass)
      c.px(x, y - 4, P.wood_dark); c.px(x - 1, y - 2, P.wood_dark); c.px(x + 1, y - 1, P.wood_dark)
    elseif split < 6 then
      for side = -1, 1, 2 do
        local hx = x + side * (2 + split) + (side < 0 and -1 or 0)
        c.rect(hx, y - 6 + split, 3, 7, P.wood)
        c.rect(side < 0 and hx + 2 or hx, y - 6 + split, 1, 7, P.brass)
      end
    else
      c.rect(x - 9, oy - 1, 7, 2, P.wood)
      c.rect(x - 9, oy - 1, 7, 1, P.brass)
      c.rect(x + 3, oy, 7, 2, P.wood)
      c.rect(x + 3, oy, 7, 1, P.brass)
    end
    if chips then
      for _, d in ipairs({ { -5, -8 }, { 4, -9 }, { 7, -6 }, { -7, -5 }, { 0, -10 } }) do
        c.px(x + d[1], y + d[2] + chips, P.brass)
      end
    end
  end
end
return clawd.sheet({
  -- The axe upright by the side, breathing, eyes on the log.
  { "ready", {
    f(500, { eyes = "right", arm_r = { 1, 2 }, hold = { "axe", 96 }, under = log() }),
    f(500, { eyes = "right", arm_r = { 1, 1 }, hold = { "axe", 96 }, lift = 1, under = log() }),
    f(500, { eyes = "focus", arm_r = { 1, 1 }, hold = { "axe", 96 }, lift = 1, under = log() }),
    f(160, { eyes = "closed", arm_r = { 1, 2 }, hold = { "axe", 96 }, under = log() }),
  } },
  -- One-shot: up, and down.
  { "chop", {
    f(240, { eyes = "right", arm_r = { 1, -2 }, hold = { "axe", 100 }, under = log() }),
    f(380, { eyes = "up", arm_r = { -1, -5 }, hold = { "axe", 128 }, lift = 1, lean = -1, under = log() }),
    f(70, { eyes = "focus", arm_r = { 3, -4 }, hold = { "axe", 62 }, lean = 1, under = log() }),
    f(90, { eyes = "focus", arm_r = { 2, -1 }, hold = { "axe", 14 }, lean = 1, crouch = 1, under = log(0, 0) }),
    f(110, { eyes = "focus", arm_r = { 2, 0 }, hold = { "axe", 6 }, lean = 1, crouch = 1, under = log(3, 2) }),
    f(260, { eyes = "focus", arm_r = { 2, 0 }, hold = { "axe", 6 }, crouch = 1, under = log(9, 6) }),
  } },
  -- A breather, the axe stood on its head, pleased with it.
  { "rest", {
    f(600, { eyes = "happy", arm_r = { 1, -1 }, hold = { "axe", 96 }, under = log(9) }),
    f(600, { eyes = "happy", arm_r = { 1, -1 }, hold = { "axe", 96 }, lift = 1, under = log(9) }),
  } },
}, { 42, 27, 12, 25 })
