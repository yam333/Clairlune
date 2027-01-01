-- Coding on a laptop held on the lap: quick typing, a pause to think, and a
-- small cheer when it works. The lid's top is the item tip, where the code
-- floats up from.
local clawd = require("clawd")
local f = clawd.frame
local function at(l, r, o)
  o = o or {}
  o.sit = true
  o.hold = { "laptop" }
  o.arm_l = { 3, l }
  o.arm_r = { -8, r }
  return o
end
return clawd.sheet({
  { "type", {
    f(140, at(3, 4, { eyes = "focus" })),
    f(140, at(4, 4, { eyes = "focus" })),
    f(140, at(3, 4, { eyes = "focus" })),
    f(140, at(4, 4, { eyes = "focus" })),
    f(220, at(3, 4, { eyes = "focus" })),
    f(140, at(4, 4, { eyes = "closed" })),
  } },
  -- Stuck on something: eyes up, then off to one side.
  { "think", {
    f(900, at(4, 4, { eyes = "up" })),
    f(700, at(4, 4, { eyes = "left" })),
    f(160, at(4, 4, { eyes = "closed" })),
  } },
  -- One-shot: it works.
  { "works", {
    f(260, { sit = true, eyes = "happy", arm_l = "up", arm_r = { -8, 4 }, hold = { "laptop" } }),
    f(260, { sit = true, eyes = "happy", arm_l = "up", arm_r = { -8, 4 }, hold = { "laptop" }, wiggle = true }),
    f(260, { sit = true, eyes = "happy", arm_l = "up", arm_r = { -8, 4 }, hold = { "laptop" } }),
    f(260, { sit = true, eyes = "happy", arm_l = "up", arm_r = { -8, 4 }, hold = { "laptop" }, wiggle = true }),
  } },
})
