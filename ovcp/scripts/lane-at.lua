-- Plays a lane at a time of the day, to the second: a countdown to midnight, a fanfare when the doors open.
return {
  name = { en = "Play a lane at a time", sv = "Spela ett spår vid ett klockslag" },
  about = {
    en = "Plays the lane at the time, every day while this is on. It covers what plays below it, as a press does. When the lane plays already, nothing happens.",
    sv = "Spelar spåret vid klockslaget, varje dag så länge det här är på. Det täcker det som spelas under, som ett tryck gör. Spelas spåret redan händer ingenting.",
  },
  line = "{lane}, {time}",
  params = {
    lane = { type = "lane", order = 1, label = { en = "The lane", sv = "Spåret" } },
    time = { type = "time", seconds = true, order = 2, label = { en = "Time, such as 18:45 or 23:59:50", sv = "Klockslag, till exempel 18:45 eller 23:59:50" } },
  },
  run = function(p)
    local function part(from)
      return tonumber(string.sub(p.time, from, from + 1)) or 0
    end
    local at = part(1) * 3600 + part(4) * 60 + part(7)
    local plan = 0 -- one higher, and what waits for its time does not come
    local planned = false -- until the minute after, so that it comes once

    local function look(set)
      if set then
        plan = plan + 1
        planned = false
      end
      local left = at - ovdj.state().wall
      if left < -43200 then
        left = left + 86400 -- over midnight
      end
      if left < 0 or left > 61 then
        planned = false
      elseif not planned then
        planned = true
        local is = plan
        ovdj.after(left * 1000, function()
          if plan == is and ovdj.state().lanes[p.lane].state ~= "playing" then
            ovdj.play(p.lane)
          end
        end)
      end
    end

    ovdj.on("time", function(e)
      look(e.set)
    end)
    look()
  end,
}
