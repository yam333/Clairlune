-- Drumming on a pair of bongos held between the feet, sitting down: an easy
-- beat, then a roll with the eyes shut. The notes rise from the head.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop
local FOLD = { 0xC8, 0xC2, 0xB0 }

-- The two drums in front, and the hands over them: the one that hits
-- (`hit`, -1 left or 1 right) is down and its drum shakes.
local function bongos(hit)
  return function(c, a)
    local x, y = a.origin[1], a.origin[2]
    for side = -1, 1, 2 do
      local w = side < 0 and 7 or 6
      local left = side < 0 and x - 8 or x + 1
      local down = hit == side and 1 or 0
      c.rect(left, y - 3 + down, w, 4 - down, P.wood)
      c.rect(left, y - 4 + down, w, 1, hit == side and P.white or FOLD)
      c.rect(left, y - 1, w, 1, P.brass)
      c.rect(left + w - 1, y - 3 + down, 1, 4 - down, P.wood_dark)
      -- (Out to the sides, clear of the eyes.)
      local hx, hy = side < 0 and x - 8 or x + 5, y - (hit == side and 5 or 7)
      c.rect(hx, hy, 3, 1, clawd.color.light)
      c.rect(hx, hy + 1, 3, 1, clawd.color.shadow)
    end
    c.rect(x - 1, y - 2, 2, 1, P.wood_dark)
  end
end
local function beat(ms, hit, o)
  o = o or {}
  o.sit = true
  o.arm_l = hit == -1 and { 1, 2 } or { 1, 1 }
  o.arm_r = hit == 1 and { -1, 2 } or { -1, 1 }
  o.extra = bongos(hit)
  return f(ms, o)
end
return clawd.sheet({
  { "play", {
    beat(150, -1, { eyes = "focus" }), beat(150, 0, { eyes = "focus" }),
    beat(150, 1, { eyes = "focus" }), beat(150, 0, { eyes = "focus" }),
    beat(150, -1, { eyes = "focus" }), beat(110, 1, { eyes = "focus" }),
    beat(110, -1, { eyes = "focus" }), beat(230, 0, { eyes = "closed" }),
  } },
  { "roll", {
    beat(70, -1, { eyes = "happy" }), beat(70, 1, { eyes = "happy" }),
    beat(70, -1, { eyes = "happy" }), beat(70, 1, { eyes = "happy" }),
    beat(70, -1, { eyes = "closed", lean = 1 }), beat(70, 1, { eyes = "closed", lean = 1 }),
    beat(70, -1, { eyes = "closed", lean = -1 }), beat(70, 1, { eyes = "closed", lean = -1 }),
  } },
  { "pause", {
    beat(700, 0, { eyes = "happy" }), beat(600, 0, { eyes = "left" }), beat(160, 0, { eyes = "closed" }),
  } },
})
