-- When a lane's song ends, another lane takes over: in a crossfade, or beat on beat.
return {
  name = { en = "Hand over when a song ends", sv = "Lämna över när en låt tar slut" },
  about = {
    en = "When the song of one lane comes to its end, another lane takes over.",
    sv = "När låten i ett spår når sitt slut tar ett annat spår över.",
  },
  line = { en = "{from} to {to}", sv = "{from} till {to}" },
  -- which parameters are the lane's hand-over: the engine makes the other lane ready, and the screens show it
  handover = { from = "from", to = "to", how = "how", length = "length", beats = "beats" },
  params = {
    from = { type = "lane", label = { en = "From", sv = "Från" }, order = 1 },
    to = { type = "lane", label = { en = "To", sv = "Till" }, order = 2 },
    how = {
      type = "choice",
      of = { "crossfade", "beat" },
      labels = { crossfade = { en = "Crossfade", sv = "Övertoning" }, beat = { en = "On the beat", sv = "På takten" } },
      default = "crossfade",
      label = { en = "How", sv = "Hur" },
      order = 3,
    },
    length = {
      type = "seconds", max = 3600, default = 4, when = { how = "crossfade" },
      label = { en = "Length", sv = "Längd" }, order = 4,
    },
    beats = {
      type = "number", min = 1, max = 64, default = 8, when = { how = "beat" },
      label = { en = "Beats", sv = "Taktslag" }, order = 5,
    },
  },
  run = function(p)
    -- told ahead of the end: the hand-over then comes at the right moment by itself
    ovdj.on("song_ending", function(e)
      if e.lane ~= p.from then
        return
      end
      if p.how == "beat" then
        ovdj.handover(p.from, p.to, "beat", p.beats)
      else
        ovdj.handover(p.from, p.to, "crossfade", p.length)
      end
    end)
  end,
}
