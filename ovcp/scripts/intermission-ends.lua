-- Tells that the intermission is soon over.
return {
  name = { en = "The intermission ends", sv = "Pausen tar slut" },
  about = {
    en = "Says so some minutes before the next period. The intermission begins when a period ends, by OVR or by hand, and is as long as the game's format says.",
    sv = "Säger till några minuter före nästa period. Pausen börjar när en period tar slut, enligt OVR eller för hand, och är så lång som matchens format säger.",
  },
  line = { en = "{before} before", sv = "{before} före" },
  params = {
    before = { type = "seconds", min = 10, max = 1800, default = 120, order = 1, label = { en = "This long before", sv = "Så här långt före" } },
    length = {
      type = "seconds", min = 60, max = 3600, optional = true, order = 2,
      label = { en = "The intermission is (empty: as the game's format says)", sv = "Pausen är (tomt: som matchens format säger)" },
    },
    deck = { type = "toggle", default = true, order = 20, label = { en = "On the Stream Deck's alert key too", sv = "Även på Stream Decks larmknapp" } },
    chime = { type = "toggle", default = false, order = 21, label = { en = "A soft chime in the headphones", sv = "Ett mjukt pling i hörlurarna" } },
  },
  run = function(p)
    local plan = 0

    ovdj.on("period_end", function(e)
      plan = plan + 1
      local is = plan
      local length = p.length or ovdj.state().intermission
      if e.last or length <= 0 then
        return
      end
      local before = math.min(p.before, length)
      ovdj.after((length - before) * 1000, function()
        if plan == is then
          ovdj.alert({
            id = "intermission",
            text = { en = "The intermission is soon over", sv = "Pausen är snart slut" },
            ends = before,
            deck = p.deck,
            chime = p.chime,
          })
        end
      end)
    end)

    ovdj.on("period_start", function()
      plan = plan + 1
      ovdj.alert({ id = "intermission" })
    end)
  end,
}
