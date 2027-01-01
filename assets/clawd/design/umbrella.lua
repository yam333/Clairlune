-- Out in the rain under a big umbrella: watching it come down, twirling the
-- umbrella so the drops fly, and a hand out to feel how hard it is.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop
local FOLD = { 0xC8, 0xC2, 0xB0 }
local HALF = { 2, 5, 8, 10, 11, 12 }

-- The umbrella over the head, its panels turned by `spin` (in panels), and
-- drops falling from its rim, `drip` px down (none: nil).
local function umbrella(spin, drip, fling)
  return function(c, a)
    local hx, hy = a.hand_r[1], a.hand_r[2]
    local cx, top = hx - 5, a.head[2] - 9
    clawd.line(c, hx, hy + 2, hx, hy - 3, P.wood_dark)
    clawd.line(c, hx, hy - 3, cx, top, P.wood_dark)
    c.px(hx - 1, hy + 3, P.wood_dark)
    for i, half in ipairs(HALF) do
      for x = -half, half do
        -- Panels narrow toward both sides, as they do on a dome.
        local turn = math.asin(math.max(-1, math.min(1, x / (half + 0.5)))) / math.pi + 0.5
        local panel = math.floor(turn * 6 + spin) % 2
        local scallop = i == #HALF and (x + 12) % 6 == 0 and math.abs(x) < half
        if not scallop then
          local red = i == #HALF and P.red_dark or P.red
          c.px(cx + x, top + i, panel == 0 and red or (i == #HALF and FOLD or P.brass))
        end
      end
    end
    c.px(cx, top, P.ink)
    if drip then
      for k, x in ipairs({ -13, -11, 11, 13 }) do
        local d = (drip + k * 3) % 8
        c.px(cx + x, top + #HALF + 1 + d, FOLD)
      end
    end
    if fling then
      for side = -1, 1, 2 do
        c.px(cx + side * (13 + fling), top + 5 - fling % 3, FOLD)
        c.px(cx + side * (12 + fling), top + 8 + fling, FOLD)
      end
    end
  end
end
local function under(ms, spin, drip, o)
  o = o or {}
  o.arm_r = o.arm_r or { -1, 0 }
  o.extra = umbrella(spin, drip, o.fling)
  return f(ms, o)
end
local spins = {}
for i = 0, 5 do
  spins[#spins + 1] = under(110, i / 3, nil, { eyes = "happy", fling = i % 3, lift = i % 3 == 0 and 1 or 0 })
end
return clawd.sheet({
  { "stand", {
    under(300, 0, 0, { eyes = "up" }), under(300, 0, 2, { eyes = "up" }),
    under(300, 0, 4, { eyes = "open" }), under(300, 0, 6, { eyes = "open", lift = 1 }),
    under(300, 0, 0, { eyes = "left", lift = 1 }), under(300, 0, 2, { eyes = "left", lift = 1 }),
    under(300, 0, 4, { eyes = "closed" }), under(300, 0, 6, { eyes = "open" }),
  } },
  { "twirl", spins },
  -- One-shot: a hand out from under it, and back with a shake.
  { "feel", {
    under(300, 0, 1, { eyes = "left", arm_l = "out", reach = 2 }),
    under(400, 0, 3, { eyes = "left", arm_l = "out", reach = 4 }),
    under(400, 0, 5, { eyes = "up", arm_l = "out", reach = 4, wiggle = true }),
    under(300, 0, 7, { eyes = "happy", arm_l = "out", reach = 4 }),
    under(250, 0, 1, { eyes = "happy", arm_l = { -2, 2 } }),
  } },
}, { 32, 26, 14, 25 })
