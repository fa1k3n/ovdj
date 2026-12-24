-- For the session files: the goal song hands over to one lane when home leads, else to nothing.
return {
  name = "Only when we lead",
  params = { from = { type = "lane" }, to = { type = "lane" } },
  run = function(p)
    ovdj.on("song_ending", function(e)
      if e.lane == p.from and ovdj.state().score.home > ovdj.state().score.away then
        ovdj.handover(p.from, p.to, "crossfade", 3)
      end
    end)
  end,
}
