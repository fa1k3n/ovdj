-- For the session files: a lane plays when the event says so.
return {
  name = "Whistle",
  params = {
    lane = { type = "lane" },
    event = { type = "choice", of = { "timeout", "penalty", "foul", "goal" } },
    side = { type = "choice", of = { "home", "away" }, default = "home" },
    points = { type = "number", optional = true },
  },
  run = function(p)
    ovdj.on(p.event, function(e)
      if e.side == p.side and (not p.points or e.points == p.points) then
        ovdj.play(p.lane)
      end
    end)
  end,
}
