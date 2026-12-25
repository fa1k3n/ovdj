-- The warm-up ends and the entrance starts on time, while the screens count down.
return {
  name = { en = "Countdown to the start", sv = "Nedräkning till start" },
  about = {
    en = "While the warm-up plays, In-game counts down to the start of the game. The entrance takes over from the warm-up on time, and it is silent at the start. A press of any other shortcut, or Stop music, takes over at once; press the warm-up again and the countdown goes on. Without the warm-up nothing happens.",
    sv = "När uppvärmningen spelas räknar In-game ner till matchstart. Intåget tar över från uppvärmningen i rätt tid, och vid start är det tyst. Ett tryck på en annan genväg, eller Stoppa musiken, tar över genast; tryck på uppvärmningen igen så fortsätter nedräkningen. Utan uppvärmningen händer inget.",
  },
  line = { en = "{warmup}, then {home}", sv = "{warmup}, sedan {home}" },
  params = {
    start = {
      type = "time", optional = true, order = 1,
      label = { en = "The game starts (empty: the time in OVR)", sv = "Matchen börjar (tomt: tiden i OVR)" },
    },
    warmup = { type = "lane", label = { en = "Warm-up", sv = "Uppvärmning" }, order = 2 },
    home = { type = "lane", label = { en = "Entrance, home team", sv = "Intåg, hemmalaget" }, order = 3 },
    away = {
      type = "lane", optional = true, order = 4,
      label = { en = "Entrance, away team (comes first)", sv = "Intåg, bortalaget (kommer först)" },
    },
    before = {
      type = "seconds", min = 10, max = 1800, default = 120, order = 5,
      label = { en = "The entrance comes before the start", sv = "Intåget kommer före start" },
    },
    gap = {
      type = "seconds", min = 5, max = 600, default = 45, order = 6,
      label = { en = "The home team comes after the away team", sv = "Hemmalaget kommer efter bortalaget" },
    },
    fade = { type = "seconds", max = 30, default = 5, label = { en = "Fade", sv = "Toning" }, order = 7 },
    quiet = { type = "toggle", default = true, label = { en = "Silent at the start", sv = "Tyst vid start" }, order = 8 },
  },
  run = function(p)
    local DAY = 86400
    local ENTRANCE = { en = "Entrance", sv = "Intåg" }
    local START = { en = "Game starts", sv = "Matchstart" }
    local plan = 0 -- one higher, and what waits for its time does not come
    local phase -- "warmup" or "entrance" while it counts down
    local at -- the start counted down to, in seconds of the day
    local by_hand = false -- somebody took over: not again before the warm-up is pressed
    local mine = {} -- the lanes that this script is about to end

    local function later(seconds, what)
      local is = plan
      ovdj.after(math.max(0, seconds) * 1000, function()
        if plan == is then
          what()
        end
      end)
    end

    local function over()
      plan, phase, at = plan + 1, nil, nil
      ovdj.show()
    end

    local function step_back()
      if phase then
        over()
        by_hand = true
        ovdj.log("taken over by hand, so the entrance does not start by itself")
        ovdj.show({ { label = { en = "You took over: no entrance by itself", sv = "Du tog över: inget intåg av sig själv" } } })
        later(60, ovdj.show)
      end
    end

    local function enter(lane, from)
      if ovdj.state().lanes[from].state == "playing" then
        mine[from] = ovdj.handover(from, lane, "crossfade", p.fade) or nil
      else
        ovdj.play(lane)
      end
    end

    local function entrance()
      if ovdj.state().lanes[p.warmup].state ~= "playing" then
        return over()
      end
      phase = "entrance"
      local start = { label = START, left = p.before }
      if p.away then
        local gap = math.min(p.gap, p.before / 2)
        enter(p.away, p.warmup)
        ovdj.show({ { label = { en = "Home team enters", sv = "Hemmalaget in" }, left = gap }, start })
        later(gap, function()
          enter(p.home, p.away)
          ovdj.show({ { label = START, left = p.before - gap } })
        end)
      else
        enter(p.home, p.warmup)
        ovdj.show({ start })
      end
      if p.quiet then
        later(p.before - p.fade, function()
          local lanes = ovdj.state().lanes
          for _, lane in ipairs({ p.warmup, p.home, p.away }) do
            if lanes[lane].state == "playing" then
              mine[lane] = true
              ovdj.fade(lane, p.fade)
            end
          end
        end)
      end
      later(p.before, over)
    end

    -- Whether there is something to count down to, and when.
    local function look()
      if by_hand or phase == "entrance" then
        return
      end
      local now = ovdj.state()
      local time = p.start or now.start
      if not time or now.lanes[p.warmup].state ~= "playing" or now.period > 0 or now.final then
        if phase then
          over()
        end
        return
      end
      local start = tonumber(string.sub(time, 1, 2)) * 3600 + tonumber(string.sub(time, 4, 5)) * 60
      if phase and at == start then
        return
      end
      local left = start - now.wall
      if left < -DAY / 2 then
        left = left + DAY
      end
      if phase then
        over()
      end
      -- too late, or this evening's game while it is morning
      if left <= p.before or left > 3 * 3600 then
        return
      end
      plan, phase, at = plan + 1, "warmup", start
      ovdj.show({ { label = ENTRANCE, left = left - p.before }, { label = START, left = left } })
      later(left - p.before, entrance)
    end

    ovdj.on("time", look)
    ovdj.on("song_start", function(e)
      if e.lane == p.warmup then
        look()
      end
    end)
    ovdj.on("pressed", function(e)
      if e.lane == p.warmup and phase ~= "entrance" then
        by_hand = false
        ovdj.after(0, look)
      else
        step_back()
      end
    end)
    local function ours(lane)
      return lane == p.warmup or lane == p.home or lane == p.away
    end
    ovdj.on("song_end", function(e)
      if ours(e.lane) and e.why == "stopped" and not mine[e.lane] then
        step_back()
      elseif e.lane == p.warmup then
        ovdj.after(0, look)
      end
      mine[e.lane] = nil
    end)
    ovdj.on("lane_stop", function(e)
      if ours(e.lane) and ovdj.state().lanes[e.lane].state == "paused" then
        step_back()
      end
    end)
    look()
  end,
}
