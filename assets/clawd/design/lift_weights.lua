-- Lifting a barbell: to the chest, over the head, a wobble, and down; then a
-- breather with it on the ground.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop

-- The barbell with its middle at (x, y); `tip` px its right end is lower.
local function barbell(c, x, y, tip)
  tip = tip or 0
  clawd.line(c, x - 14, y - tip, x + 14, y + tip, P.metal_dark)
  for side = -1, 1, 2 do
    local cy = y + side * tip
    c.rect(x + side * 11 - 1, cy - 4, 3, 9, P.ink)
    c.rect(x + side * 11 - 1, cy - 4, 1, 9, P.red_dark)
    c.rect(x + side * 14 - 1, cy - 2, 2, 5, P.red)
  end
end
local function bar(dy, tip)
  return function(c, a) barbell(c, a.origin[1], a.hand_r[2] + dy, tip) end
end
local CHEST_L, CHEST_R = { -1, 1 }, { 1, 1 }
return clawd.sheet({
  -- One-shot: up it goes.
  { "lift", {
    f(300, { eyes = "focus", crouch = 1, arm_l = CHEST_L, arm_r = CHEST_R, extra = bar(0) }),
    f(260, { eyes = "closed", crouch = 2, arm_l = CHEST_L, arm_r = CHEST_R, extra = bar(0) }),
    f(130, { eyes = "closed", arm_l = { -1, -3 }, arm_r = { 1, -3 }, extra = bar(-1) }),
    f(160, { eyes = "focus", lift = 1, arm_l = "up", arm_r = "up", extra = bar(-1) }),
  } },
  -- Held there, shaking a little.
  { "hold", {
    f(170, { eyes = "focus", arm_l = "up", arm_r = "up", extra = bar(-1) }),
    f(170, { eyes = "focus", arm_l = "up", arm_r = "up", extra = bar(-1, 1) }),
    f(170, { eyes = "closed", arm_l = "up", arm_r = "up", extra = bar(-1) }),
    f(170, { eyes = "focus", arm_l = "up", arm_r = "up", extra = bar(-1, -1) }),
  } },
  -- One-shot: down again, to the chest and to the ground.
  { "down", {
    f(160, { eyes = "focus", arm_l = { -1, -3 }, arm_r = { 1, -3 }, extra = bar(-1) }),
    f(260, { eyes = "focus", crouch = 1, arm_l = CHEST_L, arm_r = CHEST_R, extra = bar(0) }),
    f(200, { eyes = "focus", crouch = 2, arm_l = { -1, 4 }, arm_r = { 1, 4 }, extra = bar(0) }),
  } },
  { "rest", {
    f(450, { eyes = "happy", extra = function(c, a) barbell(c, a.origin[1], a.origin[2] - 4) end }),
    f(450, { eyes = "happy", lift = 1, extra = function(c, a) barbell(c, a.origin[1], a.origin[2] - 4) end }),
    f(450, { eyes = "closed", arm_r = { -3, -3 }, extra = function(c, a) barbell(c, a.origin[1], a.origin[2] - 4) end }),
    f(450, { eyes = "closed", arm_r = { -1, -3 }, extra = function(c, a) barbell(c, a.origin[1], a.origin[2] - 4) end }),
  } },
}, { 32, 27, 15, 25 })
