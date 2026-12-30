-- A goal from OVR plays the song of the player who scored, or the lane of the team.
return {
  name = { en = "Goal song at a goal", sv = "Mållåt vid mål" },
  about = {
    en = "When OVR reports a goal, the lane of the team that scored starts. A player can have a song of their own, which plays there instead. Without OVR, a press of the goal shortcut asks who scored, and plays the team's song when nobody is chosen in time. OVR can be late: a lane that has just been played is not played again.",
    sv = "När OVR rapporterar ett mål startar spåret för laget som gjorde det. En spelare kan ha en egen låt, som då spelas där i stället. Utan OVR frågar målgenvägen vem som gjorde målet, och spelar lagets låt när ingen väljs i tid. OVR kan vara sent: ett spår som nyss har spelats spelas inte igen.",
  },
  line = { en = "Home: {home}, away: {away}", sv = "Hemma: {home}, borta: {away}" },
  params = {
    home = { type = "lane", optional = true, label = { en = "Home goal", sv = "Hemmamål" }, order = 1 },
    home_players = {
      type = "players", side = "home", optional = true, order = 2,
      label = { en = "Home players with a song of their own", sv = "Hemmaspelare med en egen låt" },
    },
    away = { type = "lane", optional = true, label = { en = "Away goal", sv = "Bortamål" }, order = 3 },
    away_players = {
      type = "players", side = "away", optional = true, order = 4,
      label = { en = "Away players with a song of their own", sv = "Bortaspelare med en egen låt" },
    },
    again = {
      type = "seconds", max = 1200, default = 180,
      label = { en = "Not if it was played in the last", sv = "Inte om det har spelats de senaste" }, order = 5,
    },
    -- for the screens, which ask (#688)
    choose = {
      type = "seconds", min = 1, max = 15, default = 5,
      label = { en = "Time to choose who scored", sv = "Tid att välja vem som gjorde målet" }, order = 6,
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
      if not lane then
        return
      end
      if played[lane] then
        ovdj.log(lane .. " was played for it already")
        return
      end
      for _, player in ipairs(p[e.side .. "_players"] or {}) do
        -- a song that is gone is refused: then it is the team's
        if player.number == e.number and ovdj.play(lane, { clip = player.clip, once = true }) then
          return
        end
      end
      ovdj.play(lane)
    end)
  end,
}
