-- Playing with a yo-yo: down and up, asleep at the end of its string, and
-- all the way round.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop

-- The yo-yo `len` px from the hand along `deg`; its stripe turns with `i`.
local function yoyo(len, deg, i)
  return function(c, a)
    local hx, hy = a.hand_r[1], a.hand_r[2]
    local x, y = clawd.along(hx, hy, deg, len)
    clawd.line(c, hx, hy, x, y, { 0xC8, 0xC2, 0xB0 })
    c.rect(x - 1, y - 2, 3, 5, P.red)
    c.rect(x - 2, y - 1, 5, 3, P.red)
    if i % 2 == 0 then c.rect(x - 1, y, 3, 1, P.spark) else c.rect(x, y - 1, 1, 3, P.spark) end
  end
end
local function play(ms, len, i, o)
  o = o or {}
  o.arm_r = o.arm_r or { 4, -3 }
  o.extra = yoyo(len, o.deg or 270, i)
  return f(ms, o)
end
local bounce = {}
for i, len in ipairs({ 2, 4, 7, 9, 9, 7, 4, 2 }) do
  bounce[i] = play(95, len, i, { eyes = "right", arm_r = { 4, len < 5 and -4 or -3 } })
end
local world = { play(200, 2, 0, { eyes = "focus" }) }
for i = 0, 11 do
  world[#world + 1] = play(60, 9, i, {
    eyes = "happy", deg = 270 + i * 30, lift = (i >= 3 and i <= 8) and 1 or 0,
  })
end
world[#world + 1] = play(90, 5, 1, { eyes = "happy" })
world[#world + 1] = play(200, 2, 0, { eyes = "happy" })
return clawd.sheet({
  { "bounce", bounce },
  -- Spinning at the end of the string.
  { "sleep", {
    play(90, 9, 0, { eyes = "focus" }), play(90, 9, 1, { eyes = "focus" }),
    play(90, 9, 0, { eyes = "focus", lift = 1 }), play(90, 9, 1, { eyes = "focus", lift = 1 }),
  } },
  -- One-shot: round the world.
  { "world", world },
}, { 38, 28, 12, 27 })
