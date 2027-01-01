-- Toasting marshmallows, sitting by a campfire. Drawn with the fire on the
-- right; the engine mirrors the sprite when the fire is on the left.
local clawd = require("clawd")
local f = clawd.frame
return clawd.sheet({
  -- Turning the stick over the fire.
  { "toast", {
    f(600, { sit = true, eyes = "right", arm_r = { 2, 1 }, hold = { "marshmallow", 20 } }),
    f(600, { sit = true, eyes = "right", arm_r = { 2, 1 }, hold = { "marshmallow", 14 } }),
    f(600, { sit = true, eyes = "right", arm_r = { 2, 2 }, hold = { "marshmallow", 20 } }),
    f(600, { sit = true, eyes = "right", arm_r = { 2, 1 }, hold = { "marshmallow", 26 } }),
  } },
  -- Golden: lifted off the fire to cool.
  { "golden", {
    f(500, { sit = true, eyes = "right", arm_r = { 2, 0 }, hold = { "toasted_marshmallow", 45 } }),
    f(500, { sit = true, eyes = "happy", arm_r = { 2, 0 }, hold = { "toasted_marshmallow", 48 } }),
  } },
  -- One-shot: eaten off the stick, and very good.
  { "eat", {
    f(420, { sit = true, eyes = "closed", arm_r = { 1, 4 }, hold = { "toasted_marshmallow", 176 } }),
    f(420, { sit = true, eyes = "happy", arm_r = { 2, 3 }, hold = { "roasting_stick", 60 } }),
    f(420, { sit = true, eyes = "happy", arm_r = { 2, 3 }, hold = { "roasting_stick", 60 }, lift = 1 }),
    f(420, { sit = true, eyes = "happy", arm_r = { 2, 3 }, hold = { "roasting_stick", 60 } }),
  } },
}, { 32, 20, 11, 19 })
