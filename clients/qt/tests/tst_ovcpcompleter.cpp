// Tab completion in the OVCP terminal (DC-20).
#include "ovcpcompleter.h"

#include <QTest>

class TestOvcpCompleter : public QObject {
    Q_OBJECT
    OvcpCompleter::Sources s;

    OvcpCompleter::Result at(const QString &line) { return OvcpCompleter::complete(line, int(line.size()), s); }
    QStringList inserts(const OvcpCompleter::Result &r) {
        QStringList out;
        for (const auto &c : r.candidates)
            out << c.insert;
        return out;
    }

private slots:
    void initTestCase() {
        s.lanes = {{"1-10", "Intermission"}, {"1-20", "Break music"}, {"1-60", "Home goal"}, {"2-10", "Crowd SFX"}};
        s.channels = {"1", "2"};
        s.pfl = true;
        s.clips = {"goals/rock-the-rink", "goals/away-horn", "pause/warm up", "sfx/make-some-noise"};
        s.events = {{"0724-goal-TBY", "goal"}, {"1200-penalty-HAM", "penalty"}};
        s.sessions = {"Final 3", "Cup"};
    }

    void commandNames() {
        auto r = at("pl");
        QCOMPARE(r.line, "PLAY ");
        QCOMPARE(r.cursor, 5);
        QVERIFY(r.candidates.size() == 1);
        r = at("P");
        QCOMPARE(inserts(r), QStringList({"PLAY", "PAUSE", "PING"}));
        QCOMPARE(r.line, "P"); // no longer common beginning
        r = at("SE");
        QCOMPARE(r.line, "SESSION ");
        r = at("");
        QVERIFY(r.candidates.size() > 15);
        QCOMPARE(r.candidates[0].hint, "lane clip [SEEK ms] [LENGTH ms] [AUTO] [MIX ms [PAST a b]] [DELAY ms] [FADE ms] [AT n] [REPLACE]");
        // QUEUE is gone: LOADBG adds to a lane, CLEAR lane n takes an entry off.
        QVERIFY(at("QU").candidates.isEmpty());
    }

    void laneAddresses() {
        auto r = at("PLAY 1-6");
        QCOMPARE(r.line, "PLAY 1-60 ");
        r = at("PLAY Hom"); // by the lane's name
        QCOMPARE(r.line, "PLAY 1-60 ");
        r = at("PLAY 1-");
        QCOMPARE(inserts(r), QStringList({"1-10", "1-20", "1-60"}));
        QCOMPARE(r.candidates[2].hint, "Home goal");
        QCOMPARE(r.line, "PLAY 1-");
        QCOMPARE(r.start, 5);
        r = at("PLAY ");
        QCOMPARE(r.candidates.size(), 5); // the headphones too, when the venue has them
        // a channel too where a channel may go; STOP takes a lane only
        QCOMPARE(inserts(at("INFO ")), QStringList({"1", "2", "1-10", "1-20", "1-60", "2-10"}));
        QCOMPARE(inserts(at("STOP ")), QStringList({"1-10", "1-20", "1-60", "2-10"}));
        QCOMPARE(inserts(at("STOP 1-60 ")), QStringList({"MIX"}));
        QCOMPARE(inserts(at("CLEAR ")).size(), 4);
        QVERIFY(at("CLEAR 1-60 ").candidates.isEmpty()); // an entry number
        QCOMPARE(inserts(at("PLAY 2-10 sfx/make-some-noise ")), QStringList({"SEEK", "MIX", "PREVIEW"}));
        QVERIFY(at("PLAY 2-10 AL").candidates.isEmpty()); // gone with #264
        QCOMPARE(inserts(at("LANE MOVE 1-")), QStringList({"1-10", "1-20", "1-60"}));
        // PREVIEW goes with a clip (#77)
        QCOMPARE(inserts(at("PLAY 2-10 sfx/make-some-noise PR")), QStringList({"PREVIEW"}));
        QVERIFY(!inserts(at("PLAY 2-10 MIX 5 ")).contains("PREVIEW"));
        QCOMPARE(at("ENDPOINT 1-60 goals/rock-the-rink N").line, "ENDPOINT 1-60 goals/rock-the-rink NONE ");
        QCOMPARE(at("SHUF").line, "SHUFFLE ");
        QVERIFY(at("PLAY 2-10 x MIX ").candidates.isEmpty()); // a number
        QCOMPARE(at("MO").line, "MOVE ");
        QCOMPARE(at("MOVE 1-6").line, "MOVE 1-60 ");
        QVERIFY(at("MOVE 1-60 ").candidates.isEmpty()); // positions
    }

    // A server with no channels or no lanes yet (#47): nothing to offer where a lane goes, the rest as usual.
    void noChannelsOrLanes() {
        OvcpCompleter::Sources none;
        auto at0 = [&](const QString &line) { return OvcpCompleter::complete(line, int(line.size()), none); };
        QVERIFY(at0("PLAY ").candidates.isEmpty());
        QVERIFY(at0("PLAY 1-").candidates.isEmpty());
        QCOMPARE(at0("PLAY 1-6").line, "PLAY 1-6");
        QVERIFY(at0("INFO ").candidates.isEmpty());
        QVERIFY(at0("LANE LIST ").candidates.isEmpty());
        QCOMPARE(at0("LANE A").line, "LANE ADD ");
        QVERIFY(at0("LANE ADD ").candidates.isEmpty()); // an address of a lane to be
        QCOMPARE(at0("LANE ADD 3-10 Bells AU").line, "LANE ADD 3-10 Bells AUTO ");
        QVERIFY(at0("LOADBG 1-60 go").candidates.isEmpty()); // no clips either
        none.channels = {"3"};
        QCOMPARE(inserts(at0("INFO ")), QStringList({"3"}));
        QCOMPARE(inserts(at0("MIXER ")), QStringList({"3", "MASTER"}));
    }

    void clipsQuotedWhenNeeded() {
        auto r = at("LOADBG 1-60 go");
        QCOMPARE(r.line, "LOADBG 1-60 goals/");
        QCOMPARE(inserts(r), QStringList({"goals/rock-the-rink", "goals/away-horn"}));
        QCOMPARE(at("LOADBG 1-60 goals/r").line, "LOADBG 1-60 goals/rock-the-rink ");
        QCOMPARE(at("LOADBG 1-20 pau").line, "LOADBG 1-20 \"pause/warm up\" ");
        QCOMPARE(at("LOADBG 1-20 \"pause/w").line, "LOADBG 1-20 \"pause/warm up\" ");
        QCOMPARE(inserts(at("LOADBG 1-60 goals/x ")), QStringList({"SEEK", "MIX", "AT", "REPLACE"}));
        QVERIFY(at("LOADBG 1-60 goals/x SEEK ").candidates.isEmpty()); // a number
        QVERIFY(at("LOADBG 1-60 goals/x AT ").candidates.isEmpty());
        QCOMPARE(at("LOADBG 1-60 goals/x A").line, "LOADBG 1-60 goals/x AT ");
        QCOMPARE(inserts(at("LOADBG 1-60 goals/x REPLACE ")), QStringList({"SEEK", "MIX", "AT"}));
        QCOMPARE(inserts(at("LOADBG 1-60 goals/x AT 2 ")), QStringList({"SEEK", "MIX", "AT", "REPLACE"}));
    }

    void keywords() {
        QCOMPARE(inserts(at("MIXER 1 ")), QStringList({"DUCK", "MASTERVOLUME", "MUTE", "CURVE", "LOUDNESS", "PFL"}));
        QCOMPARE(inserts(at("MIXER 1 MUTE ")), QStringList({"ON", "OFF"}));
        QCOMPARE(inserts(at("MIXER MASTER ")), QStringList({"VOLUME"}));
        // the headphones (#215)
        QCOMPARE(inserts(at("MIXER PFL ")), QStringList({"BLEND", "MASTERVOLUME", "OUTPUT", "TEST"}));
        QCOMPARE(inserts(at("MIXER 1-60 PFL ")), QStringList({"ON", "OFF"}));
        QCOMPARE(inserts(at("MIXER 1 PFL ")), QStringList({"ON", "OFF"}));
        QCOMPARE(inserts(at("PLAY PFL goals/away-horn ")), QStringList({"SEEK", "LENGTH", "LANE"}));
        QCOMPARE(at("PLAY PFL goals/away-horn LANE Hom").line, "PLAY PFL goals/away-horn LANE 1-60 ");
        QCOMPARE(inserts(at("MIXER 1 LOUDNESS ")), QStringList({"OFF", "-18", "-14"}));
        QCOMPARE(inserts(at("MIXER 1-60 ")), QStringList({"VOLUME", "PFL"}));
        QCOMPARE(at("MIXER 1 CURVE s").line, "MIXER 1 CURVE SQUARE ");
        QCOMPARE(inserts(at("MIXER 1 CURVE L")), QStringList({"LINEAR", "LOG"}));
        QCOMPARE(inserts(at("SUBSCRIBE STATE ")), QStringList({"TIME", "MATCH", "SPECTRUM", "HEALTH"}));
        QCOMPARE(inserts(at("LANE SET 1-20 RESUME o")), QStringList({"ON", "OFF"}));
        QCOMPARE(at("LANE SET 1-20 RESUME of").line, "LANE SET 1-20 RESUME OFF ");
        QCOMPARE(inserts(at("LANE SET 1-20 RESUME ON ")), QStringList({"NAME", "AUTO", "MIX", "LOOP", "SHUFFLE", "HOLD", "THEN", "WITH"}));
        QCOMPARE(at("LANE SET 1-20 AU").line, "LANE SET 1-20 AUTO ");
        QCOMPARE(inserts(at("LANE SET 1-20 AUTO ")), QStringList({"ON", "OFF"}));
        QCOMPARE(inserts(at("LANE SET 1-20 AUTO ON ")), QStringList({"NAME", "RESUME", "MIX", "LOOP", "SHUFFLE", "HOLD", "THEN", "WITH"}));
        QCOMPARE(inserts(at("LANE SET 1-20 AUTO ON MIX ")), QStringList{"BEAT"}); // or a number
        // on the beat (#529): the number may be left out, and the crossfade that stands in for it comes after it
        for (const char *n : {"", "16 "}) {
            const QStringList next = inserts(at(qPrintable(QString("LANE SET 1-20 AUTO ON MIX BEAT ") + n)));
            QVERIFY(next.contains("MIX") && next.contains("LOOP") && !next.contains("AUTO"));
        }
        const QStringList after = inserts(at("LANE SET 1-20 MIX BEAT 8 MIX 2000 "));
        QVERIFY(after.contains("AUTO") && !after.contains("MIX"));
        QVERIFY(!inserts(at("LANE SET 1-20 MIX BEAT AUTO ON ")).contains("MIX"));
        // a hand-over and the lanes that start with one (#220)
        QCOMPARE(at("PLAY 1-60 TH").line, "PLAY 1-60 THEN ");
        QVERIFY(at("PLAY 1-60 THEN ").candidates.isEmpty());
        QCOMPARE(at("LANE SET 1-60 THEN O").line, "LANE SET 1-60 THEN OFF ");
        QCOMPARE(inserts(at("LANE SET 1-60 THEN 1-20 ")), QStringList({"MIX", "BEAT"}));
        QVERIFY(at("LANE SET 1-60 THEN 1-20 MIX ").candidates.isEmpty()); // a number
        QVERIFY(inserts(at("LANE SET 1-60 THEN 1-20 BEAT ")).contains("WITH")); // the number may be left out
        QVERIFY(!inserts(at("LANE SET 1-60 THEN 1-20 BEAT 8 ")).contains("THEN"));
        QVERIFY(inserts(at("LANE SET 1-60 WITH ")).contains("2-10") && inserts(at("LANE SET 1-60 WITH ")).contains("OFF"));
        QVERIFY(inserts(at("LANE SET 1-60 WITH 2-10 ")).contains("1-20") && inserts(at("LANE SET 1-60 WITH 2-10 ")).contains("THEN"));
        QVERIFY(!inserts(at("LANE SET 1-60 WITH 2-10 ")).contains("2-10"));
        QVERIFY(!inserts(at("LANE SET 1-60 WITH OFF ")).contains("1-20"));
        QCOMPARE(at("LANE ADD 1-35 x RES").line, "LANE ADD 1-35 x RESUME ");
        QCOMPARE(inserts(at("LANE ADD 1-35 x RESUME ON ")), QStringList({"AUTO", "MIX", "LOOP", "SHUFFLE", "HOLD", "THEN", "WITH"}));
        // LOOP (#46): the lane starts over after its last song.
        QCOMPARE(at("LANE SET 1-20 LO").line, "LANE SET 1-20 LOOP ");
        QCOMPARE(inserts(at("LANE SET 1-20 LOOP ")), QStringList({"ON", "OFF"}));
        QCOMPARE(at("LANE SET 1-20 LOOP o").candidates.size(), 2);
        QCOMPARE(inserts(at("LANE SET 1-20 SHUFFLE ")), QStringList({"ON", "OFF"}));
        QCOMPARE(inserts(at("LANE SET 1-20 AUTO ON LOOP ON ")), QStringList({"NAME", "RESUME", "MIX", "SHUFFLE", "HOLD", "THEN", "WITH"}));
        QCOMPARE(inserts(at("LANE ADD 1-35 x LOOP ON ")), QStringList({"RESUME", "AUTO", "MIX", "SHUFFLE", "HOLD", "THEN", "WITH"}));
        QCOMPARE(inserts(at("MATCH SET SCORE 2 ")), QStringList());
        QCOMPARE(inserts(at("MATCH SET SCORE 2 1 ")).size(), 6);
        QCOMPARE(inserts(at("MATCH SET RUN ")), QStringList({"ON", "OFF"}));
        QCOMPARE(at("MATCH GAME o").line, "MATCH GAME OFF ");
        QCOMPARE(inserts(at("MATCH OVR ")), QStringList({"ON", "OFF"}));
        QCOMPARE(inserts(at("MATCH GAMETIME ")), QStringList({"OVR", "PROFIXIO", "GENIUS", "GPIO", "OFF"}));
        QCOMPARE(inserts(at("MATCH MATCHDATA ")), QStringList({"OVR", "PROFIXIO", "GENIUS", "OFF"}));
        QCOMPARE(at("STREAM").line, "STREAMING ");
        QCOMPARE(inserts(at("STREAMING ")), QStringList({"SPOTIFY", "LINK", "FIND", "MATCH"}));
        QCOMPARE(inserts(at("MEDIA ")), QStringList({"LIST", "EXPORT"}));
        QCOMPARE(at("STREAMING li").line, "STREAMING LINK ");
        QCOMPARE(at("STREAMING sp").line, "STREAMING SPOTIFY ");
        QCOMPARE(inserts(at("STREAMING SPOTIFY LO")), QStringList({"LOGIN", "LOGOUT"}));
        QVERIFY(at("STREAMING LINK ").candidates.isEmpty()); // a link
        QVERIFY(at("SPOTIFY ").candidates.isEmpty());        // gone (#39)
    }

    void matchEventsAndSessions() {
        auto r = at("MATCH READ ");
        QCOMPARE(inserts(r), QStringList({"0724-goal-TBY", "1200-penalty-HAM"}));
        QCOMPARE(r.candidates[1].hint, "penalty");
        QCOMPARE(at("match unread 12").line, "match unread 1200-penalty-HAM ");
        QCOMPARE(at("SESSION LOAD F").line, "SESSION LOAD \"Final 3\" ");
        QCOMPARE(at("SESSION LOAD \"Final 3\" ").line, "SESSION LOAD \"Final 3\" FRESH ");
        QCOMPARE(at("SESSION DELETE c").line, "SESSION DELETE Cup ");
    }

    void afterAReqTagAndInTheMiddle() {
        QCOMPARE(at("REQ 7 PI").line, "REQ 7 PING ");
        QVERIFY(at("REQ 7").candidates.isEmpty());
        // the cursor in the middle: the rest of the line stays
        const QString line = "PLAY 1-6 goals/x";
        const auto r = OvcpCompleter::complete(line, 8, s);
        QCOMPARE(r.line, "PLAY 1-60 goals/x");
        QCOMPARE(r.cursor, 10);
    }

    void nothingFits() {
        auto r = at("XYZ ");
        QVERIFY(r.candidates.isEmpty());
        QCOMPARE(r.line, "XYZ ");
        r = at("PLAY 9-");
        QCOMPARE(r.line, "PLAY 9-");
        QVERIFY(at("PING ").candidates.isEmpty());
    }

    // A streaming track by its title or artist (DC-36, #42): the list shows "title – artist", the line gets the clip.
    void streamingTracksByTitleOrArtist() {
        OvcpCompleter::Sources t = s;
        t.tracks = {{"spotify:track:aaa", "Rock The Rink", "The Zambonis"},
                    {"spotify:track:bbb", "Organ Fanfare", "Blue Line Band"},
                    {"goals/rock-the-rink", "Rock the Rink", "Arena Band"}};
        auto at = [&](const QString &line) { return OvcpCompleter::complete(line, int(line.size()), t); };
        auto r = at("LOADBG 1-50 rock");
        QCOMPARE(inserts(r), QStringList({"goals/rock-the-rink", "spotify:track:aaa"}));
        QCOMPARE(r.line, "LOADBG 1-50 rock"); // nothing in common to fill in: what is typed stays
        QCOMPARE(r.candidates[0].label, ""); // a file shows its name, its title as the hint
        QCOMPARE(r.candidates[0].hint, "Rock the Rink");
        QCOMPARE(r.candidates[1].label, "Rock The Rink – The Zambonis");
        QCOMPARE(r.candidates[1].hint, "spotify:track:aaa");
        QCOMPARE(at("LOADBG 1-50 zamb").line, "LOADBG 1-50 spotify:track:aaa ");
        QCOMPARE(at("PLAY 1-60 organ").line, "PLAY 1-60 spotify:track:bbb ");
        QCOMPARE(at("PLAY 1-60 BLUE line").line, "PLAY 1-60 BLUE line"); // one word at a time unquoted …
        QCOMPARE(at("PLAY 1-60 \"blue line").line, "PLAY 1-60 spotify:track:bbb "); // … several in quotes
        QCOMPARE(inserts(at("START 1-60 rink")), QStringList({"goals/rock-the-rink", "spotify:track:aaa"})); // any word
        QVERIFY(at("LOADBG 1-50 ink").candidates.isEmpty()); // the beginning of a word only
        QCOMPARE(at("CINF fanf").line, "CINF spotify:track:bbb ");
        QCOMPARE(at("LOADBG 1-50 spotify:track:b").line, "LOADBG 1-50 spotify:track:bbb "); // by its id too
        QCOMPARE(at("LOADBG 1-50 spo").line, "LOADBG 1-50 spotify:track:"); // the common beginning, as for files
        // every track where a clip goes, after the files; CLS takes a folder: files only
        QCOMPARE(inserts(at("PLAY 1-60 ")).mid(4, 2), QStringList({"spotify:track:aaa", "spotify:track:bbb"}));
        QCOMPARE(inserts(at("CLS ")), s.clips.mid(0, 2) + QStringList({"\"pause/warm up\"", "sfx/make-some-noise"}));
        // a lane is still found by its name, not by a track's
        QCOMPARE(at("PLAY Hom").line, "PLAY 1-60 ");
    }

    void applyingACandidate() {
        const auto [line, cursor] = OvcpCompleter::apply("PLAY 1- MIX 300", 7, 5, "1-60");
        QCOMPARE(line, "PLAY 1-60 MIX 300");
        QCOMPARE(cursor, 10);
    }
};

QTEST_GUILESS_MAIN(TestOvcpCompleter)
#include "tst_ovcpcompleter.moc"
