-- The warm-up ends and the entrance starts on time, while the screens count down.
return {
  name = { en = "Countdown to the start", sv = "Nedräkning till start" },
  about = {
    en = "In-game, the phones and the Stream Deck count down to the entrance and to the start of the game. With a warm-up and an entrance chosen, the entrance takes over from the warm-up on time, and it is silent at the start: only while the warm-up plays, so without it nothing happens. A press of any other shortcut, or Stop music, takes over at once; press the warm-up again and the countdown goes on.",
    sv = "In-game, telefonerna och Stream Deck räknar ner till intåget och till matchstart. Med uppvärmning och intåg valda tar intåget över från uppvärmningen i rätt tid, och vid start är det tyst: bara när uppvärmningen spelas, så utan den händer inget. Ett tryck på en annan genväg, eller Stoppa musiken, tar över genast; tryck på uppvärmningen igen så fortsätter nedräkningen.",
  },
  line = { en = "{start} {home}", sv = "{start} {home}" },
  params = {
    start = {
      type = "time", optional = true, order = 1,
      label = { en = "The game starts (empty: the time in OVR)", sv = "Matchen börjar (tomt: tiden i OVR)" },
    },
    warmup = { type = "lane", optional = true, label = { en = "Warm-up (none: only the alerts)", sv = "Uppvärmning (ingen: bara larmen)" }, order = 2 },
    home = { type = "lane", optional = true, label = { en = "Entrance, home team", sv = "Intåg, hemmalaget" }, order = 3 },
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
    ahead = {
      type = "seconds", min = 10, max = 3600, default = 120, order = 7,
      label = { en = "Say so this long before the entrance", sv = "Säg till så här långt före intåget" },
    },
    fade = { type = "seconds", max = 30, default = 5, label = { en = "Fade", sv = "Toning" }, order = 8 },
    quiet = { type = "toggle", default = true, label = { en = "Silent at the start", sv = "Tyst vid start" }, order = 9 },
    deck = { type = "toggle", default = true, order = 20, label = { en = "On the Stream Deck's alert key too", sv = "Även på Stream Decks larmknapp" } },
    chime = { type = "toggle", default = false, order = 21, label = { en = "A soft chime in the headphones", sv = "Ett mjukt pling i hörlurarna" } },
  },
  run = function(p)
    local DAY = 86400
    local ENTRANCE = { en = "Entrance", sv = "Intåg" }
    local LATE = { en = "The clock was set: the start has passed, so no entrance by itself", sv = "Klockan ställdes: starten har passerat, så inget intåg av sig själv" }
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

    local function tell(text, left)
      ovdj.alert({ id = "start", text = text, ends = left, deck = p.deck, chime = p.chime })
    end

    local function over()
      plan, phase, at = plan + 1, nil, nil
      ovdj.alert({ id = "start" })
    end

    local function step_back()
      if phase and p.warmup then
        over()
        by_hand = true
        ovdj.log("taken over by hand, so the entrance does not start by itself")
        ovdj.alert({ text = { en = "You took over: no entrance by itself", sv = "Du tog över: inget intåg av sig själv" }, deck = p.deck })
      end
    end

    local function enter(lane, from)
      if from and ovdj.state().lanes[from].state == "playing" then
        mine[from] = ovdj.handover(from, lane, "crossfade", p.fade) or nil
      else
        ovdj.play(lane)
      end
    end

    -- `before`: how long is left to the start.
    local function entrance(before)
      phase = "entrance"
      if not p.warmup then
        tell(START, before)
        return later(before, over)
      end
      if ovdj.state().lanes[p.warmup].state ~= "playing" then
        return over()
      end
      if p.away and p.home then
        local gap = math.min(p.gap, before / 2)
        enter(p.away, p.warmup)
        tell({ en = "Home team enters", sv = "Hemmalaget in" }, gap)
        later(gap, function()
          enter(p.home, p.away)
          tell(START, before - gap)
        end)
      else
        if p.home or p.away then
          enter(p.home or p.away, p.warmup)
        else
          mine[p.warmup] = true
          ovdj.fade(p.warmup, p.fade)
        end
        tell(START, before)
      end
      if p.quiet then
        later(before - p.fade, function()
          local lanes = ovdj.state().lanes
          for lane in pairs({ [p.warmup] = 1, [p.home or 0] = 1, [p.away or 0] = 1 }) do
            if lanes[lane] and lanes[lane].state == "playing" then
              mine[lane] = true
              ovdj.fade(lane, p.fade)
            end
          end
        end)
      end
      later(before, over)
    end

    -- Whether there is something to count down to, and when. `set`: the computer's clock was set, so the plan is made again.
    -- An entrance that has begun goes on as it began.
    local function look(set)
      if by_hand or phase == "entrance" then
        return
      end
      local now = ovdj.state()
      local time = p.start or now.start
      if not time or (p.warmup and now.lanes[p.warmup].state ~= "playing") or now.period > 0 or now.final then
        if phase then
          over()
        end
        return
      end
      local start = tonumber(string.sub(time, 1, 2)) * 3600 + tonumber(string.sub(time, 4, 5)) * 60
      if phase and at == start and not set then
        return
      end
      local left = start - now.wall
      if left < -DAY / 2 then
        left = left + DAY
      end
      if phase then
        over()
        -- by the right time the warm-up is already to end
        if left > 0 and left <= p.before then
          plan = plan + 1
          return entrance(left)
        elseif left <= 0 and p.warmup then
          ovdj.alert({ text = LATE, deck = p.deck })
        end
      end
      -- too late, or this evening's game while it is morning
      if left <= p.before or left > 3 * 3600 then
        return
      end
      plan, phase, at = plan + 1, "warmup", start
      local entry = left - p.before
      later(entry - p.ahead, function()
        tell(ENTRANCE, math.min(entry, p.ahead))
      end)
      later(left - p.before, function()
        entrance(p.before)
      end)
    end

    ovdj.on("time", function(e)
      look(e.set)
    end)
    ovdj.on("song_start", function(e)
      if e.lane == p.warmup then
        look()
      end
    end)
    ovdj.on("pressed", function(e)
      if e.lane == p.warmup and phase ~= "entrance" then
        by_hand = false
        ovdj.after(0, function()
          look()
        end)
      else
        step_back()
      end
    end)
    -- a shortcut: the warm-up starts, and it counts down from there
    ovdj.on("run", function()
      by_hand = false
      if p.warmup and phase ~= "entrance" and ovdj.state().lanes[p.warmup].state ~= "playing" then
        ovdj.play(p.warmup)
      end
      look()
    end)
    local function ours(lane)
      return lane == p.warmup or lane == p.home or lane == p.away
    end
    ovdj.on("song_end", function(e)
      if ours(e.lane) and e.why == "stopped" and not mine[e.lane] then
        step_back()
      elseif e.lane == p.warmup then
        ovdj.after(0, function()
          look()
        end)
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
