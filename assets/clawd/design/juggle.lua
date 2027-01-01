-- Juggling three balls in a cascade: each flies from hand to hand over the
-- head and back. The balls are drawn from one phase, so the loop is exact.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop
local STEPS = 12
local BALLS = { P.red, P.brass, P.purple }

-- The balls at step `i` of the cascade, thrown `height` px above the hands.
local function balls(i, height)
  return function(c, a)
    local l, r = a.hand_l, a.hand_r
    for k, color in ipairs(BALLS) do
      local u = (2 * i / STEPS + 2 * (k - 1) / 3) % 2
      local from, to = r, l
      if u >= 1 then u, from, to = u - 1, l, r end
      local x = from[1] + (to[1] - from[1]) * u
      local y = from[2] - 1 - 4 * height * u * (1 - u)
      c.rect(math.floor(x), math.floor(y + 0.5) - 1, 2, 2, color)
    end
  end
end
-- A hand dips to catch and rises to throw, the two taking turns.
local function cascade(ms, height, eyes)
  local out = {}
  for i = 0, STEPS - 1 do
    local r, l = ({ 2, 1, 0, 1 })[i % 4 + 1], ({ 0, 1, 2, 1 })[i % 4 + 1]
    out[#out + 1] = f(ms, {
      eyes = eyes,
      arm_l = { -2, l },
      arm_r = { 2, r },
      lift = i % 4 == 0 and 1 or 0,
      extra = balls(i, height),
    })
  end
  return out
end
-- The three balls held in the hands.
local function held(c, a)
  c.rect(a.hand_l[1] - 1, a.hand_l[2] - 2, 2, 2, BALLS[1])
  c.rect(a.hand_r[1], a.hand_r[2] - 2, 2, 2, BALLS[2])
  c.rect(a.hand_r[1], a.hand_r[2] - 4, 2, 2, BALLS[3])
end
return clawd.sheet({
  { "juggle", cascade(90, 11, "up") },
  -- Higher and slower.
  { "high", cascade(120, 15, "happy") },
  -- One-shot: caught, and a bow.
  { "bow", {
    f(300, { eyes = "happy", arm_l = { -2, 0 }, arm_r = { 2, 0 }, extra = held, lift = 1 }),
    f(500, { eyes = "closed", arm_l = { -2, 2 }, arm_r = { 2, 2 }, extra = held, crouch = 2 }),
    f(500, { eyes = "happy", arm_l = { -2, 0 }, arm_r = { 2, 0 }, extra = held }),
  } },
}, { 26, 27, 12, 26 })
