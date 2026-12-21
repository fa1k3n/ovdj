*** Settings ***
Documentation     Planning, Tracks, Sessions and Settings on RCP (#23), and Game type with the lane's look
...               and sound-effect pads (#49, #65, #88), against a real rinkdj-rcp (fake audio, demo clips). What the client
...               sent is read from its RCP terminal.
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ On RCP
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Keywords ***
Start RinkDJ On RCP
    Start RCP Server
    Start Client    --rcp-terminal
    RCP Should Be Connected
    Resize Window    1366    768
    Should Be Visible    rcp-ingame

*** Test Cases ***
The Other Views Talk To The Server And Name The Pads
    [Tags]    DC-37
    Go To    planning
    Text Should Be    rcp-conn    Connected
    Text Should Contain    footer-server    Server 127.0.0.1:
    # the Stream Deck is the helper's, set in Settings: no Deck view
    Should Not Be Visible    rcp-nav-deck
    Should Be Visible    plan-1-20
    ${title}=    Get Property    plan-1-20    title
    Should Be Equal    ${title}    Break music
    # the header's scoreboard is the match's
    Text Should Be    rcp-score-home    0
    Click    rcp-score
    Click    rcp-score-home-plus
    RCP Log Should Contain    → MATCH SET HOME 1
    Text Should Be    rcp-score-home    1
    Click    rcp-score-home-minus
    RCP Log Should Contain    → MATCH SET HOME 0
    Click    rcp-period-next
    RCP Log Should Contain    → MATCH SET PERIOD
    Click    rcp-score
    Should Not Be Visible    rcp-score-editor
    Take Screenshot    planning

F1 To F8 And Esc Act On The Other Views Too
    [Tags]    DC-37
    Go To    planning
    RCP Send    LOADBG 1-60 goals/rock-the-rink
    # the RCP terminal, a window of its own, had the keys: the view gets them back
    Press Key    F1    item=view-planning
    RCP Log Should Contain    → PLAY 1-60${SPACE}${SPACE}\[REQ
    # Esc stops what sounds, once the server said it plays
    Sleep    0.5s
    Press Key    Escape    item=view-planning
    RCP Log Should Contain    → STOP 1-60 MIX 800

Planning Shows What Each Press Plays And Moves It
    [Tags]    DC-60
    RCP Send    LOADBG 1-20 pause/organ-loop
    RCP Send    LOADBG 1-20 pause/warmup-mix
    # a mix: two songs on one press
    RCP Send    LOADBG 1-20 goals/rock-the-rink LENGTH 10000
    RCP Send    LOADBG 1-20 goals/away-horn SEEK 1000 LENGTH 5000 AUTO
    Go To    planning
    Text Should Be    plan-1-20-0    › Organ Loop
    Text Should Be    plan-1-20-1    · Warmup Mix
    Text Should Be    plan-1-20-2    · Rock The Rink → Away Horn
    # a click makes it the next one, and nothing changes place
    Click    plan-1-20-2
    RCP Log Should Contain    → CUE 1-20 3
    Text Should Be    plan-1-20-2    › Rock The Rink → Away Horn
    Text Should Be    plan-1-20-0    · Organ Loop
    Take Screenshot    planning-mix
    # and back: one before it is as any other
    Click    plan-1-20-0
    RCP Log Should Contain    → CUE 1-20 1
    Text Should Be    plan-1-20-0    › Organ Loop
    Text Should Be    plan-1-20-2    · Rock The Rink → Away Horn
    # dragged to another pad, whole
    Drag    plan-1-20-2    plan-1-40
    RCP Log Should Contain    → MOVE 1-20 PLAN 3 1 COUNT 2 TO 1-40
    Text Should Be    plan-1-40-0    › Rock The Rink → Away Horn
    # within its pad: before the song it is let go on
    Drag    plan-1-20-1    plan-1-20-0
    RCP Log Should Contain    → MOVE 1-20 PLAN 2 1
    Text Should Be    plan-1-20-0    › Warmup Mix
    # taken off, both its songs
    # by Delete, once clicked
    Click    plan-1-40-0
    Press Key    Delete    item=plan-1-40-0
    RCP Log Should Contain    → CLEAR 1-40 PLAN 1 COUNT 2
    Should Not Be Visible    plan-1-40-0
    # a song that has played stays where it is in the plan, and Delete takes it off as any other
    RCP Send    PLAY 1-20
    RCP Send    STOP 1-20 MIX 0
    Text Should Be    plan-1-20-0    · Warmup Mix
    Text Should Be    plan-1-20-1    › Organ Loop
    Take Screenshot    planning-songs
    Click    plan-1-20-0
    Press Key    Backspace    item=plan-1-20-0
    RCP Log Should Contain    → CLEAR 1-20 PLAN 1
    Text Should Be    plan-1-20-0    › Organ Loop
    Should Not Be Visible    plan-1-20-1
    # while a song plays, too: the one clicked is next, where it is
    RCP Send    LOADBG 1-20 goals/rock-the-rink
    RCP Send    LOADBG 1-20 pause/warmup-mix
    RCP Send    PLAY 1-20
    Text Should Be    plan-1-20-0    ▶ Organ Loop
    Click    plan-1-20-2
    RCP Log Should Contain    → CUE 1-20 3
    Text Should Be    plan-1-20-1    · Rock The Rink
    Text Should Be    plan-1-20-2    › Warmup Mix
    RCP Send    STOP 1-20 MIX 0

A Lane Stays Where It Is Scrolled To
    [Tags]    DC-60
    FOR    ${i}    IN RANGE    14
        RCP Send    LOADBG 1-40 goals/rock-the-rink
        RCP Send    LOADBG 1-40 pause/organ-loop
    END
    Go To    planning
    Item Property Should Be    plan-1-40-strip    contentX    0
    # held near the end of the lane, it scrolls, and what is in the hand is seen, faint, where it lands
    Drag And Hold    plan-1-40-0    plan-1-40-strip    0.98
    Item Property Should Be    plan-1-40-ghost    visible    true
    Sleep    1s
    Take Screenshot    planning-drag
    Let Go    plan-1-40-strip    0.98
    RCP Log Should Contain    → MOVE 1-40 PLAN 1
    ${x}=    Get Property    plan-1-40-strip    contentX
    Should Be True    ${x} > 100
    # taking a song off, with one playing at the other end, leaves it there
    RCP Send    CUE 1-40 1
    RCP Send    PLAY 1-40
    Text Should Be    plan-1-40-0    ▶ Organ Loop
    RCP Send    CLEAR 1-40 PLAN 4
    Should Not Be Visible    plan-1-40-27
    Item Property Should Be    plan-1-40-strip    contentX    ${x}
    RCP Send    STOP 1-40 MIX 0
    RCP Send    CLEAR 1-40 PLAN 1 COUNT 27

The Timeline Makes A Mix And Takes It Apart
    [Tags]    DC-62
    [Teardown]    Click    plan-view-covers
    RCP Send    LOADBG 1-40 goals/rock-the-rink
    RCP Send    LOADBG 1-40 pause/organ-loop
    RCP Send    LOADBG 1-40 goals/away-horn
    Go To    planning
    Click    plan-view-timeline
    # every lane shows its songs; low ones, their bars alone
    Should Be Visible    tl-1-40-song-3
    ${tall}=    Get Property    tl-1-40    height
    Click    tl-view
    FOR    ${i}    IN RANGE    3
        Click    tl-height-less
    END
    Should Not Be Visible    tl-1-40-song-3
    FOR    ${i}    IN RANGE    3
        Click    tl-height-more
    END
    Should Be Visible    tl-1-40-song-3
    ${other}=    Get Property    tl-1-50    height
    ${own}=    Get Property    tl-1-40    height
    Should Be Equal    ${other}    ${own}
    # a pinch makes a second wider, in every lane
    ${w}=    Get Property    tl-1-40-song-1    width
    Pinch    tl-1-40-strip    2    0.1
    ${x}=    Get Property    tl-1-40-song-1    width
    Should Be True    1.9 < ${x} / ${w} < 2.1
    Pinch    tl-1-40-strip    0.5    0.1
    # the whole lane, and back
    Click    tl-view
    Click    tl-1-40-0-bar
    ${w}=    Get Property    tl-1-40-song-1    width
    Click    tl-whole
    ${x}=    Get Property    tl-1-40-song-1    width
    Should Be True    ${x} < ${w}
    Click    tl-whole
    Item Property Should Be    tl-1-40-song-1    width    ${w}
    # the tools are icons, named under the mouse
    Click    tl-tool-mix
    Should Be Visible    tl-tool-mix-tip
    # a crossfade between two songs makes them one mix
    Drag And Hold    tl-tool-mix    tl-1-40-song-1    0.2
    Item Property Should Be    tl-1-40-line    visible    true
    Let Go    tl-1-40-song-1    0.2
    RCP Log Should Contain    → LOADBG 1-40 pause/organ-loop AUTO MIX 2000 PLAN 2 REPLACE
    Text Should Be    tl-1-40-0    Rock The Rink → Organ Loop
    # it is a thing of its own, chosen: made longer by its ends, and by its edge
    Text Should Be    tl-1-40-song-2-join    Crossfade 2 s
    Click    tl-1-40-song-2-join-more
    Text Should Be    tl-1-40-song-2-join    Crossfade 2.1 s
    RCP Log Should Contain    → LOADBG 1-40 pause/organ-loop AUTO MIX 2100 PLAN 2 REPLACE
    # the line stands three seconds before it, to be heard with Space
    Take Screenshot    planning-timeline
    Press Key    Space    item=timeline
    RCP Log Should Contain    → PLAY 1-40 PREVIEW PLAN 1 SEEK
    Text Should Be    tl-play    Pause
    Press Key    Space    item=timeline
    Text Should Be    tl-play    Play
    # Delete makes it a clean cut, and again: each its own press
    Press Key    Delete    item=timeline
    Text Should Be    tl-1-40-song-2-join    Cut
    Text Should Be    tl-1-40-0    Rock The Rink → Organ Loop
    Press Key    Delete    item=timeline
    Text Should Be    tl-1-40-1    Organ Loop
    Click    tl-first
    Drag And Hold    tl-tool-mix    tl-1-40-song-1    0.2
    Let Go    tl-1-40-song-1    0.2
    Text Should Be    tl-1-40-0    Rock The Rink → Organ Loop
    # zoomed out, the whole mix is in sight
    Click    tl-zoom-less
    Click    tl-zoom-less
    Click    tl-zoom-less
    # an edge is dragged: the song ends earlier, and the fade-out is set by its handle
    Drag    tl-1-40-song-2-end    tl-1-40-song-2
    RCP Log Should Contain    → LOADBG 1-40 pause/organ-loop SEEK 0 LENGTH
    Click    tl-1-40-song-2-fade
    # cut short with none set, the server fades a second
    Text Should Be    tl-1-40-song-2-fadeout    Fade-out 1 s
    Click    tl-1-40-song-2-fadeout-more
    Text Should Be    tl-1-40-song-2-fadeout    Fade-out 1.1 s
    # the transport: to the next song and back, and the whole mix from its start
    Click    tl-first
    Text Should Be    tl-time    0:00.0
    Click    tl-next
    Text Should Not Contain    tl-time    0:00.0
    Click    tl-stop
    Text Should Be    tl-time    0:00.0
    Click    tl-play
    Text Should Be    tl-play    Pause
    # another lane clicked is the one that plays: the first is quiet, and Space starts the other
    RCP Send    LOADBG 1-30 goals/away-horn
    Should Be Visible    tl-1-30-song-1
    Click    tl-1-30-0-bar
    RCP Log Should Contain    → STOP 1-40
    Text Should Be    tl-play    Play
    Press Key    Space    item=timeline
    RCP Log Should Contain    → PLAY 1-30 PREVIEW PLAN 1
    Click    tl-stop
    # Delete takes the chosen song away
    Press Key    Delete    item=timeline
    RCP Log Should Contain    → CLEAR 1-30 PLAN 1
    Should Not Be Visible    tl-1-30-song-1
    # one song is dragged out of the mix, to another lane
    Drag    tl-1-40-song-2    tl-1-30
    RCP Log Should Contain    → MOVE 1-40 PLAN 2 1 TO 1-30
    Text Should Be    tl-1-30-0    Organ Loop
    Text Should Be    tl-1-40-0    Rock The Rink
    # the scissors: a click in a song makes two of it, that follow each other
    Click    tl-scissors
    Click    tl-1-40-song-1
    Text Should Be    tl-1-40-0    Rock The Rink → Rock The Rink
    RCP Log Should Contain    AUTO PLAN 2
    Text Should Be    tl-1-40-song-2-join    Cut
    Take Screenshot    planning-cut
    Click    tl-arrow
    # the songs to drag in are a drawer
    Click    plan-library
    Should Not Be Visible    plan-drawer
    Click    plan-library
    Should Be Visible    plan-drawer
    Click    plan-view-covers
    Should Be Visible    plan-1-40-1
    RCP Send    CLEAR 1-40 PLAN 1 COUNT 3
    RCP Send    CLEAR 1-30 PLAN 1
    Should Not Be Visible    plan-1-30-0

A Song Is Found And Dragged To A Pad
    [Tags]    DC-60
    Go To    planning
    Type Into    plan-search    horn aw
    Text Should Be    plan-song-0    Away Horn
    Drag    plan-song-0    plan-1-30
    RCP Log Should Contain    → LOADBG 1-30 goals/away-horn PLAN 1
    Text Should Be    plan-1-30-0    › Away Horn
    RCP Send    CLEAR 1-30 1

The Pads Are The Tracks Of Planning
    [Tags]    DC-61
    Go To    planning
    # added, and named at once
    Click    plan-addpad
    RCP Log Should Contain    → LANE ADD 1-70 "New lane"
    Type Into    plan-1-70-name    Timeout
    Press Key    Return    item=plan-1-70-name
    RCP Log Should Contain    → LANE SET 1-70 NAME Timeout
    Item Property Should Be    plan-1-70    title    Timeout
    # dragged by its name to another place: the order on the screen, not the server's
    ${before}=    Get Property    plan-1-70    y
    Drag    plan-1-70-head    plan-1-50-head
    ${after}=    Get Property    plan-1-70    y
    Should Be True    ${after} < ${before}
    Take Screenshot    planning-pads
    # after its last song it stops, or starts over
    Item Property Should Be    plan-1-70-loop    on    false
    Click    plan-1-70-loop
    RCP Log Should Contain    → LANE SET 1-70 LOOP ON
    Item Property Should Be    plan-1-70-loop    on    true
    # and its songs in a random order: apart from that
    Click    plan-1-70-shuffle
    RCP Log Should Contain    → LANE SET 1-70 SHUFFLE ON
    Item Property Should Be    plan-1-70-shuffle    on    true
    Item Property Should Be    plan-1-70-loop    on    true
    # and what a stop does: the song waits where it is, and the next press goes on
    Click    plan-1-70-hold
    RCP Log Should Contain    → LANE SET 1-70 HOLD ON
    Item Property Should Be    plan-1-70-hold    on    true
    RCP Send    PLAY 1-70 goals/rock-the-rink
    RCP Send    STOP 1-70
    Text Should Be    plan-1-70-0    ▶ Rock The Rink
    # taken away on the second click, with the song it holds
    Click    plan-1-70-off
    Text Should Contain    plan-1-70-note    again
    Click    plan-1-70-off
    RCP Log Should Contain    → LANE REMOVE 1-70
    Should Not Be Visible    plan-1-70

Shuffle Keeps The Order Of The Plan
    [Tags]    DC-61
    RCP Send    CLEAR 1-20 PLAN 1
    RCP Send    LOADBG 1-20 pause/warmup-mix
    RCP Send    LOADBG 1-20 goals/rock-the-rink
    RCP Send    LOADBG 1-20 pause/organ-loop
    Go To    planning
    Should Be Visible    plan-1-20-4
    Text Should Be    plan-1-20-4    · Organ Loop
    Item Property Should Be    plan-1-20-0    name    Rock The Rink
    ${a}=    Get Property    plan-1-20-0    name
    ${b}=    Get Property    plan-1-20-1    name
    ${c}=    Get Property    plan-1-20-2    name
    Click    plan-1-20-shuffle
    Item Property Should Be    plan-1-20-shuffle    on    true
    FOR    ${i}    IN RANGE    3
        RCP Send    PLAY 1-20
        RCP Send    STOP 1-20 MIX 0
        Item Property Should Be    plan-1-20-0    name    ${a}
        Item Property Should Be    plan-1-20-1    name    ${b}
        Item Property Should Be    plan-1-20-2    name    ${c}
    END
    Click    plan-1-20-shuffle

Tracks Sets Where A Song Starts And Adds Songs
    [Tags]    DC-39
    RCP Send    LOADBG 1-10 pause/organ-loop
    Go To    tracks
    # the pads by name, as In-game orders them: Intermission is the sixth
    Text Should Be    tab-5    Intermission
    Click    tab-5
    Type Into    add-link    pause/warmup-mix
    Click    btn-add-link
    RCP Log Should Contain    → LOADBG 1-10 pause/warmup-mix
    Text Should Be    track-1    Warmup Mix
    Click    track-0
    Text Should Be    edit-title    Organ Loop
    # the handles: a click and the arrow keys, a tenth of a second at a time
    Click    start-grip
    Press Key    Right    item=start-grip
    RCP Log Should Contain    → START 1-10 pause/organ-loop 100
    Text Should Be    start-value    Start 0:00.1
    Press Key    Left    item=start-grip
    RCP Log Should Contain    → START 1-10 pause/organ-loop 0
    Text Should Be    start-value    Start 0:00.0
    # dragged: sent once, when it is let go
    Drag    start-grip    track-line
    RCP Log Should Contain    → START 1-10 pause/organ-loop 30
    Text Should Not Contain    start-value    0:00.0
    Drag    end-grip    btn-remove
    Take Screenshot    tracks-handles
    # a song of the music folder found by a word of its name
    Type Into    add-link    horn
    Text Should Contain    add-found-0    orn
    Take Screenshot    tracks-found
    Click    add-found-0
    RCP Log Should Contain    → LOADBG 1-10 goals/away-horn
    Text Should Be    add-link    ${EMPTY}
    # Enter, or Add, takes the first
    Type Into    add-link    ROCK the
    Press Key    Return    item=add-link
    RCP Log Should Contain    → LOADBG 1-10 goals/rock-the-rink
    Text Should Be    track-3    Rock The Rink
    # not a song of the music folder or a link: nothing is sent
    Type Into    add-link    no such song
    Click    btn-add-link
    RCP Log Should Not Contain    → LOADBG 1-10 "no such song"
    # a link goes to the server (no Spotify logged in here: it says so)
    Type Into    add-link    https://open.spotify.com/track/abc
    Click    btn-add-link
    RCP Log Should Contain    → STREAMING LINK https://open.spotify.com/track/abc
    # Start = playhead, while the song plays on this pad
    Text Should Be    tab-0    Home goal
    Click    tab-0
    RCP Send    PLAY 1-60 goals/rock-the-rink
    Sleep    0.5s
    Click    track-0
    Text Should Be    edit-title    Rock The Rink
    Should Be Visible    playhead
    Text Should Contain    cue-text    start here
    Click    btn-setstart
    RCP Log Should Contain    → START 1-60 goals/rock-the-rink
    # a click in the song plays from there
    Click    track-line
    RCP Log Should Contain    → CALL 1-60 SEEK 47
    Text Should Contain    now-value    0:4
    # Space is CUE here, and the music goes on; Restart plays from the start point again
    Press Key    Space    item=view-tracks
    RCP Log Should Contain    → START 1-60 goals/rock-the-rink 4
    RCP Log Should Not Contain    → PAUSE
    Text Should Contain    start-value    Start 0:4
    Drag    start-grip    btn-setstart
    Text Should Contain    start-value    Start 0:0
    Click    btn-restart
    Text Should Contain    now-value    0:0
    RCP Send    STOP 1-60 MIX 0
    Take Screenshot    tracks
    # a waiting song can be taken off
    Click    tab-5
    Click    track-1
    Click    btn-remove
    RCP Log Should Contain    → CLEAR 1-10 2
    Text Should Be    track-1    Away Horn

Tracks Previews A Song And Sets Where It Ends
    [Tags]    DC-44    DC-45
    RCP Send    LOADBG 1-40 goals/rock-the-rink
    Go To    tracks
    Text Should Be    tab-2    Penalty
    Click    tab-2
    Click    track-0
    Text Should Be    edit-title    Rock The Rink
    Text Should Be    end-value    To the end
    # a preview plays it as it will play, and leaves it unplayed
    Click    btn-preview
    RCP Log Should Contain    → PLAY 1-40 goals/rock-the-rink PREVIEW
    Sleep    0.5s
    Should Be Visible    playhead
    Click    btn-setend
    RCP Log Should Contain    → ENDPOINT 1-40 goals/rock-the-rink
    RCP Log Should Contain    101 ENDPOINT
    Text Should Contain    end-value    End 0:0
    Take Screenshot    tracks-end-point
    RCP Send    STOP 1-40 MIX 0
    Go To    planning
    Text Should Be    plan-1-40-0    › Rock The Rink
    # the end point goes, and moves again
    Go To    tracks
    Click    tab-2
    Click    track-0
    Click    btn-end-none
    RCP Log Should Contain    → ENDPOINT 1-40 goals/rock-the-rink NONE
    Text Should Be    end-value    To the end
    Click    end-grip
    Press Key    Left    item=end-grip
    Text Should Be    end-value    End 1:34.9
    # not playing: a click previews it from there, and the start point stays
    Click    track-line
    RCP Log Should Contain    → PLAY 1-40 goals/rock-the-rink SEEK 47
    Text Should Be    start-value    Start 0:00.0
    Text Should Be    btn-preview    Stop
    Click    btn-preview
    Text Should Be    btn-preview    Play

A Song Has Its Own Level
    [Tags]    DC-66    RP-108
    Go To    tracks
    Click    tab-2
    Click    track-0
    Text Should Be    edit-title    Rock The Rink
    Text Should Be    gain-value    0 dB
    Click    btn-gain-down
    RCP Log Should Contain    → GAIN goals/rock-the-rink -1.0
    RCP Log Should Contain    101 GAIN
    Text Should Be    gain-value    −1.0 dB
    Click    btn-gain-down
    Text Should Be    gain-value    −2.0 dB
    Take Screenshot    tracks-level
    # the same song elsewhere has it too: it is the song's
    RCP Send    GAIN goals/rock-the-rink
    RCP Log Should Contain    -2.0
    Click    btn-gain-up
    Click    btn-gain-up
    RCP Log Should Contain    → GAIN goals/rock-the-rink NONE
    Text Should Be    gain-value    0 dB

Tracks Shows A Preview Once, Stops It And Shows Where It Plays
    [Tags]    DC-50
    RCP Send    LOADBG 1-50 goals/rock-the-rink
    RCP Send    LOADBG 1-50 pause/organ-loop
    Go To    tracks
    Text Should Be    tab-1    Away goal
    Click    tab-1
    Click    track-0
    Text Should Be    edit-title    Rock The Rink
    Should Not Be Visible    now-value
    Click    btn-preview
    RCP Log Should Contain    → PLAY 1-50 goals/rock-the-rink PREVIEW
    Text Should Be    btn-preview    Stop
    # shown once: the cue, marked as the one previewed, not also as a song playing
    Text Should Be    track-0-mark    ▷
    Text Should Be    track-1    Organ Loop
    Should Not Be Visible    track-2
    Should Be Visible    playhead
    Text Should Contain    now-value    0:0
    Take Screenshot    tracks-preview
    Click    btn-preview
    RCP Log Should Contain    → STOP 1-50
    Text Should Be    btn-preview    Play
    Should Not Be Visible    now-value
    # the lane is as it was: nothing played
    Text Should Be    track-0    Rock The Rink
    Should Be Visible    track-0-remove

Tracks Moves Songs By Dragging And Takes One Off
    [Tags]    DC-51
    RCP Send    LOADBG 1-50 pause/warmup-mix
    Go To    tracks
    Click    tab-1
    Text Should Be    track-2    Warmup Mix
    Drag    track-2    track-0
    RCP Log Should Contain    → MOVE 1-50 PLAN 3 1
    Text Should Be    track-0    Warmup Mix
    Text Should Be    track-1    Rock The Rink
    Drag    track-0    track-2
    RCP Log Should Contain    → MOVE 1-50 PLAN 1 3
    Text Should Be    track-2    Warmup Mix
    Click    track-1-remove
    RCP Log Should Contain    → CLEAR 1-50 2
    Text Should Be    track-1    Warmup Mix
    # a played song can be neither moved nor taken off, and the app says why
    RCP Send    PLAY 1-50
    RCP Send    STOP 1-50 MIX 0
    Text Should Be    track-0    Rock The Rink
    Text Should Be    track-0-mark    ✓
    Should Not Be Visible    track-0-remove
    Click    track-0
    Should Be Disabled    btn-remove
    Text Should Contain    remove-hint    cannot be removed
    Take Screenshot    tracks-played

Sessions Are The Server's
    [Tags]    DC-40
    Go To    sessions
    Text Should Be    session-current    Not saved yet
    Type Into    session-name    Robot one
    Click    btn-saveas
    RCP Log Should Contain    → SESSION SAVE "Robot one"
    Text Should Be    session-current    Robot one
    Text Should Be    session-0-name    Robot one
    # the name taken: a second click replaces it
    Type Into    session-name    Robot one
    Click    btn-saveas
    Text Should Be    btn-saveas    Replace it
    Click    btn-saveas
    RCP Log Should Contain    → SESSION SAVE "Robot one" OVERWRITE
    Click    btn-save
    RCP Log Should Contain    → SESSION SAVE${SPACE}${SPACE}\[REQ
    # with music playing, a second click stops it and loads
    RCP Send    PLAY 1-60 goals/rock-the-rink
    Sleep    1s
    Click    session-0-fresh
    Text Should Be    session-0-fresh    Click again
    RCP Log Should Not Contain    → SESSION LOAD
    Click    session-0-fresh
    RCP Log Should Contain    → STOP 1-60 MIX 0
    RCP Log Should Contain    → SESSION LOAD "Robot one" FRESH
    Take Screenshot    sessions
    Type Into    session-name    Robot two
    Click    btn-saveas
    Text Should Be    session-0-name    Robot two
    Click    session-0-delete
    Click    session-0-delete
    RCP Log Should Contain    → SESSION DELETE "Robot two"
    Text Should Be    session-0-name    Robot one

Sessions Set The Teams By Hand And List Them
    [Tags]    DC-46    DC-47
    Go To    sessions
    Type Into    team-home-name    Testby HC
    Type Into    team-home-short    tby
    Type Into    team-away-name    Provstads IF
    Click    btn-teams
    RCP Log Should Contain    → MATCH SET HOMENAME "Testby HC" HOMECODE TBY AWAYNAME "Provstads IF"
    # the header shows the short forms; the server made the away one from the name
    Text Should Be    rcp-score-homecode    TBY
    Text Should Be    rcp-score-awaycode    PRO
    Text Should Be    team-away-short    PRO
    Type Into    session-name    Robot teams
    Click    btn-saveas
    Text Should Be    session-0-name    Robot teams
    Text Should Contain    session-0-info    Testby HC – Provstads IF
    Text Should Contain    session-0-info    songs
    Take Screenshot    sessions-teams

Settings Choose The Game On OVR
    [Tags]    DC-48
    Go To    settings
    Text Should Be    ovr-game-text    No game chosen
    Click    btn-ovr-change
    RCP Log Should Contain    → MATCH GAMES
    # this server is built without OVR: it says so instead of a list
    Text Should Contain    ovr-games-note    built without OVR
    Take Screenshot    settings-ovr

Settings Show The Server And Spotify Through It
    [Tags]    DC-41
    Go To    settings
    Text Should Contain    server-status    Connected to 127.0.0.1:
    # the server's Spotify, whether or not it is built with it (logging in: 16_rcp_spotify.robot)
    Should Be Visible    spotify-status
    Should Be Visible    toggle-deck
    Should Be Visible    padtext-medium
    Take Screenshot    settings

The Songs Are Made Equally Loud From Setup
    [Tags]    DC-63
    Go To    settings
    Text Should Be    loudness-text    -18 LUFS
    Click    toggle-loudness
    RCP Log Should Contain    → MIXER 1 LOUDNESS -18
    Text Should Be    toggle-loudness    On
    # another screen's change shows here
    Other Client Sends    MIXER 1 LOUDNESS -16
    Text Should Be    loudness-text    -16 LUFS
    Take Screenshot    loudness
    Click    toggle-loudness
    RCP Log Should Contain    → MIXER 1 LOUDNESS OFF
    Text Should Be    toggle-loudness    Off

A Game Type Is Previewed Then Loaded
    [Tags]    DC-42    DC-43
    Go To    gametype
    Text Should Contain    gametype-now    7 pads, 0 sound effects
    Should Be Disabled    gt-save
    Click    gt-load
    Text Should Contain    gt-file-1    Normal match
    Take Screenshot    gametype-list
    Click    gt-file-1
    Text Should Be    gametype-preview-head    Load this game type?
    Text Should Be    gametype-preview-name    Normal match
    Text Should Contain    gametype-missing    not in this computer's music folder
    RCP Log Should Contain    → GAMETYPE CHECK {
    RCP Log Should Not Contain    → GAMETYPE LOAD
    Take Screenshot    gametype-preview
    Click    gametype-confirm
    RCP Log Should Contain    → GAMETYPE LOAD {
    Text Should Be    gametype-preview-head    Loaded
    Text Should Contain    gametype-now    9 pads, 4 sound effects
    Text Should Be    gt-name-now    Normal match
    Click    gametype-cancel
    Should Not Be Visible    gametype-preview
    Take Screenshot    gametype
    # In-game: the lane's colour and icon, and the PAD lanes as sound effects (#65)
    Go To    in-game
    ${color}=    Get Property    rcp-pad-1-60    color
    Should Be Equal    ${color}    \#f0a050
    ${icon}=    Get Property    rcp-pad-1-60    icon
    Should Be Equal    ${icon}    puck
    Should Be Visible    rcp-preset-2-20
    Should Not Be Visible    rcp-pad-2-10
    Click    rcp-preset-2-20
    RCP Log Should Contain    → PLAY 2-20 sfx/goal-horn ALONGSIDE
    Take Screenshot    ingame-gametype

On A Server With No Pads In-game Loads The Standard Game Type In One Click
    [Tags]    DC-42
    RCP Send    GAMETYPE LOAD {"format":"rinkdj-game-type","version":1,"name":"Empty","lanes":[]}
    Go To    in-game
    Text Should Be    rcp-nosetup-text    No pads set up yet
    Take Screenshot    ingame-no-pads
    Click    rcp-loadstd
    Should Not Be Visible    rcp-nosetup
    Text Should Be    rcp-pad-name-1-60    Home goal
    Should Be Visible    rcp-preset-2-10
    Go To    gametype
    Text Should Contain    gametype-now    6 pads, 1 sound effect

The Pads Are Edited And Saved As A Preset
    [Tags]    DC-53    DC-54
    Go To    gametype
    Click    gametype-cancel
    Click    gt-pad-1-20
    Type Into    gt-name    Paus
    Click    gt-color-2aa198
    RCP Log Should Contain    → LANE SET 1-20 NAME Paus
    RCP Log Should Contain    → LANE SET 1-20 COLOR \#2aa198
    Text Should Be    gt-pad-1-20    Paus
    Type Into    gt-find    organ
    Click    gt-found-0
    RCP Log Should Contain    → LOADBG 1-20 pause/organ-loop
    # a new pad, first on the screen, and one left out of In-game
    Click    gt-addpad
    Should Be Visible    gt-pad-1-70
    Type Into    gt-name    Uppvärmning
    Drag    gt-pad-1-70    gt-pad-1-60
    Item Property Should Be    gt-pad-1-70    index    0
    Item Property Should Be    gt-pad-1-60    index    1
    Click    gt-show-1-10
    Take Screenshot    gametype-edited
    Go To    in-game
    Text Should Be    rcp-pad-name-1-70    Uppvärmning
    Should Not Be Visible    rcp-pad-1-10
    Take Screenshot    ingame-edited
    Go To    gametype
    Click    gt-saveas
    Type Into    gt-saveas-name    F14 - Brinken
    Click    gt-saveas-ok
    Text Should Be    gt-name-now    F14 - Brinken
    Text Should Contain    gametype-now    F14 - Brinken.json
    # removed on the second click; then the file is not as the pads are
    Click    gt-pad-1-70
    Click    gt-remove
    Should Be Visible    gt-pad-1-70
    Click    gt-remove
    Should Not Be Visible    gt-pad-1-70
    Text Should Contain    gametype-now    unsaved changes
    # loaded again: the pad is back
    Click    gt-load
    Click    gt-file-1
    Should Be Visible    gametype-unsaved
    Click    gametype-confirm
    Text Should Be    gametype-preview-head    Loaded
    Click    gametype-cancel
    Should Be Visible    gt-pad-1-70
    Text Should Not Contain    gametype-now    unsaved changes

New Game Clears The Played Marks
    [Tags]    DC-38
    Go To    planning
    Click    btn-newgame
    Text Should Be    btn-newgame    Click again: new game
    Click    btn-newgame
    RCP Log Should Contain    → SESSION
