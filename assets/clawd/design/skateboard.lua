-- On a skateboard: rocking to keep the balance, a jump with the board under
-- the feet, and a flip, with the board turning over in the air.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop

-- The board under the feet, `up` px off the ground, its nose `tilt` px
-- higher than its tail. `flip` is which side shows: nil the deck edge on,
-- 1 its underside, 2 its grip.
local function board(up, tilt, flip)
  return function(c, ox, oy)
    local y = oy - 2 - up
    for x = -10, 10 do
      local d = -math.floor(tilt * x / 10 + 0.5)
      local curl = math.abs(x) >= 9 and 1 or 0
      if flip then
        c.rect(ox + x, y - 1 + d, 1, 4, flip == 1 and P.purple or P.ink)
      else
        c.px(ox + x, y + d - curl, P.purple)
        c.px(ox + x, y + d + 1 - curl, P.purple_dark)
      end
    end
    for _, wx in ipairs({ -7, 6 }) do
      local d = -math.floor(tilt * wx / 10 + 0.5)
      if not flip then c.rect(ox + wx, y + d + 2, 2, 1, P.brass)
      elseif flip == 1 then c.rect(ox + wx, y + d, 2, 2, P.brass) end
    end
  end
end
local function ride(ms, tilt, o)
  o = o or {}
  o.raise = 3 + (o.up or 0)
  o.under = board(o.up or 0, tilt, o.flip)
  o.arm_l = o.arm_l or { -3, tilt > 0 and 1 or -1 }
  o.arm_r = o.arm_r or { 3, tilt > 0 and -1 or 1 }
  return f(ms, o)
end
return clawd.sheet({
  { "ride", {
    ride(220, 0, { eyes = "open" }), ride(260, 1, { eyes = "right", lean = -1 }),
    ride(220, 0, { eyes = "right" }), ride(260, -1, { eyes = "right", lean = 1 }),
    ride(220, 0, { eyes = "open" }), ride(260, 1, { eyes = "happy", lean = -1 }),
  } },
  -- One-shot: a jump, the board at the feet all the way.
  { "ollie", {
    ride(220, 0, { eyes = "focus", crouch = 2 }),
    ride(90, 3, { eyes = "focus", up = 3, lean = -1 }),
    ride(100, 2, { eyes = "happy", up = 7, arm_l = "up", arm_r = "up" }),
    ride(150, 0, { eyes = "happy", up = 9, crouch = 1, arm_l = "up", arm_r = "up" }),
    ride(100, -1, { eyes = "happy", up = 6, arm_l = "up", arm_r = "up" }),
    ride(90, 0, { eyes = "focus", up = 2 }),
    ride(200, 0, { eyes = "focus", crouch = 2 }),
  } },
  -- One-shot: the board turns over once under it.
  { "flip", {
    ride(220, 0, { eyes = "focus", crouch = 2 }),
    f(90, { eyes = "focus", raise = 7, arm_l = "up", arm_r = "up", under = board(3, 2) }),
    f(90, { eyes = "open", raise = 12, crouch = 1, arm_l = "up", arm_r = "up", under = board(4, 0, 2) }),
    f(90, { eyes = "open", raise = 14, crouch = 1, arm_l = "up", arm_r = "up", under = board(5, 0, 1) }),
    f(90, { eyes = "open", raise = 13, crouch = 1, arm_l = "up", arm_r = "up", under = board(5, 0, 2) }),
    f(90, { eyes = "happy", raise = 9, arm_l = "up", arm_r = "up", under = board(5, 0) }),
    ride(90, 0, { eyes = "happy", up = 2 }),
    ride(220, 0, { eyes = "happy", crouch = 2 }),
  } },
}, { 28, 32, 13, 31 })
