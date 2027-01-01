-- Paper planes: folding one, sending it off, then watching it sail away.
-- Drawn throwing to the right; the flight is the engine's projectile.
local clawd = require("clawd")
local f = clawd.frame
return clawd.sheet({
  { "fold", {
    f(450, { eyes = "focus", arm_l = { 4, 3 }, arm_r = { -8, 3 }, hold = { "paper" } }),
    f(450, { eyes = "focus", arm_l = { 5, 2 }, arm_r = { -8, 3 }, hold = { "paper" } }),
    f(450, { eyes = "focus", arm_l = { 4, 3 }, arm_r = { -7, 2 }, hold = { "paper_plane" } }),
    f(450, { eyes = "focus", arm_l = { 5, 3 }, arm_r = { -7, 3 }, hold = { "paper_plane" } }),
  } },
  -- One-shot: taking aim, arm back, then the throw.
  { "throw", {
    f(350, { eyes = "right", arm_r = { 3, -2 }, hold = { "paper_plane" } }),
    f(350, { eyes = "right", arm_r = { 1, -3 }, hold = { "paper_plane" }, lean = -1 }),
    f(160, { eyes = "right", arm_r = "out", reach = 3, lean = 1 }),
  } },
  { "watch", {
    f(700, { eyes = "right", arm_r = "out", reach = 2 }),
    f(900, { eyes = "right", lift = 1 }),
    f(900, { eyes = "happy" }),
    f(900, { eyes = "happy", lift = 1 }),
  } },
}, { 28, 20, 11, 19 })
