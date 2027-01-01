-- Knitting a long striped scarf, sitting down: the needles click, the scarf
-- grows over the lap, and now and then it's held up for a look.
local clawd = require("clawd")
local f = clawd.frame
local P = clawd.prop

-- The scarf on its needles, `rows` long: it hangs in front and trails off
-- over the lap to the right. The needles stick out past both sides, one up
-- and one down, and `tick` swaps them.
local function knitting(rows, tick)
  return function(c, a)
    local x, y = a.origin[1], a.origin[2] - 4
    for side = -1, 1, 2 do
      local up = (side > 0) == tick and 1 or 0
      clawd.line(c, x + side * 4, y, x + side * 10, y - 1 - up, P.wood)
      c.px(x + side * 11, y - 1 - up, P.purple_dark) -- the knob on its end
    end
    for i = 0, rows - 1 do
      local color = i % 3 == 2 and P.brass or P.red
      if i < 5 then c.rect(x - 3, y + i, 7, 1, color)
      else c.rect(x + 4 + (i - 5), y + 3, 1, 2, color) end
    end
  end
end
-- The scarf held up between both hands.
local function held_up(c, a)
  local l, r, y = a.hand_l[1], a.hand_r[1], a.hand_l[2]
  for x = l, r do
    c.rect(x, y, 1, 3, (x - l) % 5 >= 3 and P.brass or P.red)
  end
  c.rect(l, y + 3, 1, 1, P.red_dark)
  c.rect(r, y + 3, 1, 1, P.red_dark)
end
local function work(ms, rows, tick, o)
  o = o or {}
  o.sit = true
  o.eyes = o.eyes or "focus"
  o.arm_l = { 3, tick and 2 or 3 }
  o.arm_r = { -3, tick and 3 or 2 }
  o.extra = knitting(rows, tick)
  return f(ms, o)
end
return clawd.sheet({
  { "knit", {
    work(260, 9, false), work(260, 9, true), work(260, 9, false), work(260, 9, true),
    work(260, 10, false), work(260, 10, true), work(260, 10, false), work(260, 10, true),
  } },
  -- Counting stitches with a contented look around.
  { "rest", {
    work(900, 10, false, { eyes = "happy" }),
    work(700, 10, false, { eyes = "left" }),
    work(160, 10, false, { eyes = "closed" }),
  } },
  -- One-shot: held up for a look.
  { "admire", {
    f(500, { sit = true, eyes = "open", arm_l = { -1, 2 }, arm_r = { 1, 2 }, extra = held_up }),
    f(700, { sit = true, eyes = "happy", arm_l = { -1, 1 }, arm_r = { 1, 1 }, extra = held_up }),
    f(500, { sit = true, eyes = "happy", arm_l = { -1, 2 }, arm_r = { 1, 2 }, extra = held_up }),
  } },
}, { 26, 20, 12, 19 })
