-- A goal from OVR plays the lane of the team that scored.
return {
  name = { en = "Goal song at a goal", sv = "Mållåt vid mål" },
  about = {
    en = "When OVR reports a goal, the lane of the team that scored starts. OVR can be late: a lane that has just been played is not played again.",
    sv = "När OVR rapporterar ett mål startar spåret för laget som gjorde det. OVR kan vara sent: ett spår som nyss har spelats spelas inte igen.",
  },
  line = { en = "Home: {home}, away: {away}", sv = "Hemma: {home}, borta: {away}" },
  params = {
    home = { type = "lane", optional = true, label = { en = "Home goal", sv = "Hemmamål" }, order = 1 },
    away = { type = "lane", optional = true, label = { en = "Away goal", sv = "Bortamål" }, order = 2 },
    again = {
      type = "seconds", max = 1200, default = 180,
      label = { en = "Not if it was played in the last", sv = "Inte om det har spelats de senaste" }, order = 3,
    },
  },
  run = function(p)
    local played = {}
    ovdj.on("song_start", function(e)
      if e.lane == p.home or e.lane == p.away then
        local n = (played[e.lane] or 0) + 1
        played[e.lane] = n
        ovdj.after(p.again * 1000, function()
          if played[e.lane] == n then
            played[e.lane] = nil
          end
        end)
      end
    end)
    ovdj.on("goal", function(e)
      local lane = p[e.side]
      if lane and played[lane] then
        ovdj.log(lane .. " was played for it already")
      elseif lane then
        ovdj.play(lane)
      end
    end)
  end,
}
