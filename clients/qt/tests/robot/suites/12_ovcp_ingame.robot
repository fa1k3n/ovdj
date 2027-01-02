*** Settings ***
Documentation     In-game on OVCP (#14) against a real ovdj-engine (fake audio, demo clips): the pads,
...               Announce, Fade out, Stop now, the keys, and the screen while the server is away. What the client sent
...               is read from its OVCP terminal.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop On OVCP
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start OV DJ Desktop On OVCP
    Start OVCP Server
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    Resize Window    1366    768
    Should Be Visible    ovcp-ingame
    Text Should Be    ovcp-conn    Connected

Few Shortcuts Again
    FOR    ${n}    IN RANGE    50    59
        OVCP Send    LANE REMOVE 2-${n}
    END
    Resize Window    1366    768
    Go To Setup    look
    Click    padtext-medium
    Go To    in-game

Nothing Plays Or Is Armed
    OVCP Send    STOP 1-10
    OVCP Send    LANE SET 1-10 THEN NONE
    OVCP Send    TRANSITION ARM CUT

*** Test Cases ***
In-game Is The OVCP Screen
    [Tags]    DC-21    DC-22    DC-65
    Should Be Visible    ovcp-pad-1-60
    # the lanes by their names; no layer numbers
    Text Should Be    ovcp-pad-name-1-60    Home goal
    Text Should Be    ovcp-pad-name-2-10    Crowd SFX
    ${name}=    Get Text    ovcp-pad-name-1-50
    Should Not Contain    ${name}    1-
    Text Should Be    ovcp-np-title    Nothing playing
    # the check before a game (#401) in the level meter's place, while there is nothing to measure
    Should Be Visible    check-card
    Should Not Be Visible    ovcp-meter
    # the other views are on OVCP too (#23)
    Go To    planning
    Go To    in-game
    Should Be Visible    ovcp-pad-1-60

A Tap Plays A Pad And A Tap While It Plays Stops It
    [Tags]    DC-24
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    Text Should Be    ovcp-pad-song-1-60    Rock The Rink
    Click    ovcp-pad-1-60
    OVCP Log Should Contain    → PLAY 1-60${SPACE}${SPACE}\[REQ
    # the pad says its state and no time: that is the header's (#163)
    Text Should Be    ovcp-pad-state-1-60    PLAYING
    Text Should Be    ovcp-np-title    Rock The Rink
    Text Should Contain    ovcp-np-time    0:01 /
    Take Screenshot    playing
    OVCP Send    PAUSE 1-60
    Text Should Be    ovcp-pad-state-1-60    PAUSED
    Text Should Contain    ovcp-np-time    /
    Take Screenshot    paused
    OVCP Send    RESUME 1-60
    Text Should Be    ovcp-pad-state-1-60    PLAYING
    Sleep    1s    # sooner it is a double tap (#902)
    Click    ovcp-pad-1-60
    OVCP Log Should Contain    → STOP 1-60 MIX 800
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s

A Double Tap Starts The Song And Does Not Stop It Again
    [Tags]    DC-24
    # #902: by mouse and by key; Fade out is never too early
    # a song started elsewhere: the press of the test before is forgotten
    OVCP Send    PLAY 1-60 goals/rock-the-rink
    Text Should Be    ovcp-pad-state-1-60    PLAYING
    OVCP Send    STOP 1-60 MIX 0
    # seen here too, else the first press is one that stops (#1073)
    Should Not Be Visible    ovcp-pad-state-1-60
    Text Should Be    ovcp-np-title    Nothing playing
    # longer than a second, so that a slow computer does not take one for two presses (#980)
    A Double Tap Is    20000
    FOR    ${by}    IN    mouse    key
        OVCP Send    LOADBG 1-60 goals/rock-the-rink
        Text Should Be    ovcp-pad-song-1-60    Rock The Rink
        ${before}=    OVCP Log
        IF    $by == "mouse"
            Click    ovcp-pad-1-60
            Click    ovcp-pad-1-60
            Text Should Be    ovcp-pad-state-1-60    PLAYING
            Click    ovcp-pad-1-60
        ELSE
            Press Key    F1    item=ovcp-ingame
            Press Key    F1    item=ovcp-ingame
        END
        Text Should Contain    ovcp-np-time    0:01 /
        ${after}=    OVCP Log
        Should Be Equal As Integers    ${{$after.count("→ PLAY 1-60") - $before.count("→ PLAY 1-60")}}    1
        Should Be Equal As Integers    ${{$after.count("→ STOP 1-60")}}    ${{$before.count("→ STOP 1-60")}}
        Press Key    Escape    item=ovcp-ingame
        Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
    END
    [Teardown]    A Double Tap Is    1000

A Double Tap Stops The Song And Does Not Start The Next
    [Documentation]    #965: by mouse and by key. Another song waits on the shortcut.
    [Tags]    DC-24
    FOR    ${by}    IN    mouse    key
        OVCP Send    PLAY 1-60 goals/rock-the-rink
        OVCP Send    LOADBG 1-60 pause/organ-loop
        Text Should Be    ovcp-np-title    Rock The Rink
        Text Should Be    ovcp-pad-state-1-60    PLAYING
        A Double Tap Is    20000
        ${before}=    OVCP Log
        IF    $by == "mouse"
            Click    ovcp-pad-1-60
            Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
            Click    ovcp-pad-1-60
        ELSE
            Press Key    F1    item=ovcp-ingame
            Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
            Press Key    F1    item=ovcp-ingame
        END
        Sleep    0.5s
        Text Should Be    ovcp-np-title    Nothing playing
        ${after}=    OVCP Log
        Should Be Equal As Integers    ${{$after.count("→ STOP 1-60") - $before.count("→ STOP 1-60")}}    1
        Should Be Equal As Integers    ${{$after.count("→ PLAY 1-60")}}    ${{$before.count("→ PLAY 1-60")}}
        A Double Tap Is    1000
        OVCP Send    CLEAR 1-60
    END
    Sleep    1s
    [Teardown]    A Double Tap Is    1000

A Mix Is Shown As One And Its Covers Crossfade
    [Tags]    DC-58    RP-96
    OVCP Send    LOADBG 1-60 goals/rock-the-rink LENGTH 3000 AT 1
    OVCP Send    LOADBG 1-60 pause/organ-loop SEEK 10000 LENGTH 9000 AUTO MIX 1500 FADE 3000 AT 2
    Text Should Be    ovcp-pad-song-1-60    Rock The Rink
    Click    ovcp-pad-1-60
    Text Should Be    ovcp-np-title    Rock The Rink
    # 3 s and 9 s, over 1.5 s
    Text Should Contain    ovcp-np-time    / 0:11
    Text Should Be    ovcp-np-title    Organ Loop    timeout=5s
    Text Should Contain    ovcp-np-time    / 0:11
    Item Property Should Be    ovcp-np-cover    fading    true
    Take Screenshot    mix
    Item Property Should Be    ovcp-np-cover    fading    false
    Click    ovcp-pad-1-60
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
    Sleep    1s    # the next test presses it too: no double tap (#965)

A Sound Effect Is A Shortcut Of The Second Group And Plays With The Music
    [Tags]    DC-25
    OVCP Send    LANE ADD 2-20 "Goal horn" LOOP ON COLOR #f0c94a ICON horn
    OVCP Send    LOADBG 2-20 sfx/make-some-noise
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    Text Should Be    ovcp-pad-name-2-20    Goal horn
    Click    ovcp-pad-1-60
    Text Should Be    ovcp-pad-state-1-60    PLAYING
    Click    ovcp-pad-2-20
    OVCP Log Should Contain    → PLAY 2-20
    OVCP Log Should Not Contain    ALONGSIDE
    Text Should Be    ovcp-pad-state-2-20    PLAYING
    Text Should Be    ovcp-pad-state-1-60    PLAYING
    Take Screenshot    ingame-effects
    Click    ovcp-stopnow
    # its sound is there again for the next press
    Item Property Should Be    ovcp-pad-2-20    st    cued
    OVCP Send    LANE REMOVE 2-20

The Level Of Announcements Is Set In Setup
    [Tags]    DC-24
    Go To Setup    sound
    Text Should Be    announce-level-text    20 %
    Press Key    Right    item=announce-level
    Text Should Be    announce-level-text    25 %
    Take Screenshot    settings-announce
    Go To    in-game
    Text Should Be    ovcp-announce-sub    Lowers music to 25%
    Go To Setup    sound
    Press Key    Left    item=announce-level
    Text Should Be    announce-level-text    20 %
    Go To    in-game

Announce Ducks Every Channel And Brings It Back
    [Tags]    DC-24
    Click    ovcp-announce
    OVCP Log Should Contain    → MIXER 1 DUCK 0.20 300
    OVCP Log Should Contain    → MIXER 2 DUCK 0.20 300
    Text Should Be    ovcp-announce    Announcing
    Take Screenshot    announcing
    Click    ovcp-announce
    OVCP Log Should Contain    → MIXER 1 DUCK 1.0 800
    Text Should Be    ovcp-announce    Announce    timeout=5s

Fade Out Takes Every Lane And Stop Now Cuts
    [Tags]    DC-24
    OVCP Send    PLAY 1-60 goals/rock-the-rink
    # not by its shortcut: that says PLAYING until the song before has faded out (#266)
    Text Should Be    ovcp-np-title    Rock The Rink
    Click    ovcp-stop
    OVCP Log Should Contain    → STOP 1-60 MIX 800
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
    OVCP Send    PLAY 1-60 goals/rock-the-rink
    Text Should Be    ovcp-np-title    Rock The Rink
    Click    ovcp-stopnow
    OVCP Log Should Contain    → STOP 1-60 MIX 0
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s

F1 To F8 Play The Pads And Esc Stops The Music
    [Tags]    DC-24
    OVCP Send    LOADBG 1-30 goals/away-horn
    Text Should Be    ovcp-pad-song-1-30    Away Horn
    # the pads in order: Home goal, Away goal, Penalty, Power play…
    Press Key    F4    item=ovcp-ingame
    OVCP Log Should Contain    → PLAY 1-30${SPACE}${SPACE}\[REQ
    Text Should Contain    ovcp-pad-state-1-30    PLAYING
    Press Key    Escape    item=ovcp-ingame
    OVCP Log Should Contain    → STOP 1-30 MIX 800

A Key That Is Held Down Is One Press
    [Tags]    DC-24
    # #885: each repeat was a press, and the goal song started, stopped, started…
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
    OVCP Send    LOADBG 1-30 goals/away-horn
    Text Should Be    ovcp-pad-song-1-30    Away Horn
    Hold Key    F4    repeats=12    item=ovcp-ingame
    Text Should Contain    ovcp-pad-state-1-30    PLAYING
    Sleep    1s
    Text Should Contain    ovcp-pad-state-1-30    PLAYING
    Hold Key    Space    repeats=12    item=ovcp-ingame
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
    Sleep    1s
    Text Should Be    ovcp-np-title    Nothing playing
    # in a field Space is a letter, and repeats
    Go To    tracks
    Type Into    media-search    a
    Hold Key    Space    repeats=3    item=media-search
    Text Should Be    media-search    a${SPACE*4}
    Type Into    media-search    ${EMPTY}
    Go To    in-game

Esc Closes The Score Editor And Leaves The Music Alone
    [Tags]    DC-24
    # #216: what is open over the screen goes first, and only the next Esc is for the music
    OVCP Send    PLAY 1-60 goals/rock-the-rink
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    Click    ovcp-score
    Should Be Visible    ovcp-score-editor
    Press Key    Escape    item=ovcp-ingame
    Should Not Be Visible    ovcp-score-editor
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    # the same when the key is the window's
    Click    ovcp-score
    Should Be Visible    ovcp-score-editor
    Press Key    Escape
    Should Not Be Visible    ovcp-score-editor
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    Press Key    Escape    item=ovcp-ingame
    OVCP Log Should Contain    → STOP 1-60 MIX 800
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s

Space Does What A Press Of The Playing Shortcut Does
    [Tags]    DC-69
    OVCP Send    LANE SET 1-60 HOLD OFF
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    OVCP Send    LOADBG 1-60 pause/organ-loop
    Click    ovcp-pad-1-60
    Text Should Be    ovcp-np-title    Rock The Rink
    # Stop goes to the next song: Space stops, and the next Space plays the next song
    Sleep    1s    # sooner it is a double tap (#902)
    Press Key    Space    item=ovcp-ingame
    OVCP Log Should Contain    → STOP 1-60 MIX 800
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
    # no shortcut says that it is cued (#837)
    OVCP Send    LOADBG 1-50 goals/away-horn
    Text Should Be    ovcp-pad-song-1-50    Away Horn
    Should Not Be Visible    ovcp-pad-state-1-60
    Should Not Be Visible    ovcp-pad-state-1-50
    Take Screenshot    cued
    Sleep    1s    # and so after a stop (#965)
    Press Key    Space    item=ovcp-ingame
    Text Should Be    ovcp-np-title    Organ Loop    timeout=5s
    OVCP Send    CLEAR 1-50
    # carries on where it stopped, set while it plays: Space pauses, and the next Space goes on with the same song
    OVCP Send    LANE SET 1-60 HOLD ON
    Sleep    1s    # sooner it is a double tap (#902)
    Press Key    Space    item=ovcp-ingame
    Text Should Contain    ovcp-np-lane    Paused    timeout=5s
    Sleep    1s    # a press that pauses is one that stops (#965)
    Press Key    Space    item=ovcp-ingame
    Text Should Be    ovcp-np-title    Organ Loop
    Text Should Not Contain    ovcp-np-lane    Paused    timeout=5s
    # and turned off again while it plays: Space stops it
    OVCP Send    LANE SET 1-60 HOLD OFF
    Sleep    1s    # sooner it is a double tap (#902)
    Press Key    Space    item=ovcp-ingame
    Text Should Be    ovcp-np-title    Nothing playing    timeout=5s
    OVCP Send    LANE SET 1-60 HOLD OFF
    OVCP Send    CLEAR 1-60

What The Server Warns Of Stays Until It Is Pressed
    [Tags]    DC-102
    # #218: a shortcut starts another one that has no song
    OVCP Send    LOADBG 1-60 goals/rock-the-rink
    OVCP Send    LANE SET 1-60 WITH 2-10
    Should Not Be Visible    ovcp-warning
    OVCP Send    PLAY 1-60
    Text Should Contain    ovcp-warning    did not start with Home goal: it has no song to play
    Take Screenshot    warning
    # on every view, and it covers nothing there
    Go To    planning
    Should Be Visible    ovcp-warning
    Take Screenshot    warning-set-list
    Click    ovcp-warning
    Should Not Be Visible    ovcp-warning
    Go To    in-game
    Should Not Be Visible    ovcp-warning
    # a screen that comes later is told too
    Stop Client
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    Resize Window    1366    768
    Text Should Contain    ovcp-warning    it has no song to play    timeout=5s
    Click    ovcp-warning
    OVCP Send    STOP 1-60 MIX 0
    OVCP Send    LANE SET 1-60 WITH OFF
    OVCP Send    CLEAR 1-60

A Notice Stands In The Middle, The Same On Every View
    [Tags]    DC-103
    # #235
    OVCP Send    CLEAR 1-50
    Click    ovcp-pad-1-50
    Text Should Contain    ovcp-toast    nothing cued
    Sleep    0.3s    # it fades in
    Take Screenshot    notice
    Go To    sessions
    Press Key    F2
    Text Should Contain    toast    nothing cued
    Sleep    0.3s
    Take Screenshot    notice-sessions
    ${y}=    Get Property    toast    y
    Should Be True    300 < ${y} < 400    in the middle of 768
    Go To    in-game

Pad Text Can Be Larger And Names Stay Whole
    [Tags]    DC-32
    Go To Setup    look
    Click    padtext-large
    Go To    in-game
    FOR    ${lane}    IN    1-60    1-50    1-40    1-30    1-20    1-10    2-10
        ${cut}=    Get Property    ovcp-pad-name-${lane}    truncated
        Should Not Be True    ${cut}    the name of ${lane} is cut
    END
    Take Screenshot    pad-text-large
    Go To Setup    look
    Click    padtext-medium
    Go To    in-game

Nothing Lies Over A Name However Low The Shortcuts Are
    [Documentation]    #907: with 16 shortcuts the icon covered the tops of the names' first letters.
    [Tags]    DC-23    DC-32
    FOR    ${n}    IN RANGE    50    59
        OVCP Send    LANE ADD 2-${n} "Greeting ${n}"
    END
    FOR    ${size}    IN    small    medium    large
        Go To Setup    look
        Click    padtext-${size}
        Go To    in-game
        FOR    ${high}    IN    1040    980    900    840    768    700    640
            Resize Window    1440    ${high}
            Sleep    0.1s
            FOR    ${lane}    IN    1-60    1-50    1-10    2-50    2-58
                Should Not Overlap    ovcp-pad-icon-${lane}    ovcp-pad-name-${lane}
            END
            ${pad}=    Get Property    ovcp-pad-2-50    height
            Log    ${size}, ${high}: a shortcut is ${pad} high
        END
        Resize Window    1440    700
        Take Screenshot    icons-${size}
    END
    [Teardown]    Run Keywords    Screenshot If Failed    AND    Few Shortcuts Again

The Covers Of A Mix Are Left Out Where The Name Needs The Line
    [Documentation]    #1034: on a low shortcut they stood behind the end of a long name.
    [Tags]    DC-23    DC-62
    OVCP Send    LANE ADD 2-50 "A Greeting To All Who Came By Bus From Far Away Tonight"
    FOR    ${n}    IN RANGE    51    59
        OVCP Send    LANE ADD 2-${n} "Greeting ${n}"
    END
    OVCP Send    LOADBG 2-50 pause/organ-loop LENGTH 3000 AT 1
    OVCP Send    LOADBG 2-50 pause/warmup-mix LENGTH 9000 AUTO MIX 1500 AT 2
    Resize Window    1440    1040
    Should Be Visible    ovcp-pad-mix-2-50
    Should Not Overlap    ovcp-pad-mix-2-50    ovcp-pad-name-2-50
    Take Screenshot    mix-high
    FOR    ${high}    IN    700    640
        Resize Window    1440    ${high}
        Should Not Be Visible    ovcp-pad-mix-2-50
        Should Be Visible    ovcp-pad-name-2-50
        Take Screenshot    mix-low-${high}
    END
    [Teardown]    Run Keywords    Screenshot If Failed    AND    Few Shortcuts Again

Low Shortcuts Say How They Go Over And Where The One That Plays Goes
    [Documentation]    #907: the sign of an armed crossfade stands under the icon when the name is beside it; the chip of what
    ...               comes at the end of the song is there when there is height for it and the name.
    [Tags]    DC-23    DC-97    DC-163
    FOR    ${n}    IN RANGE    50    59
        OVCP Send    LANE ADD 2-${n} "Greeting ${n}"
    END
    OVCP Send    LOADBG 1-50 pause/organ-loop
    OVCP Send    LOADBG 1-10 pause/warmup-mix
    OVCP Send    LANE SET 1-10 THEN 1-50 MIX 2000
    OVCP Send    TRANSITION ARM CROSSFADE 4000
    OVCP Send    PLAY 1-10
    Text Should Be    ovcp-pad-state-1-10    PLAYING
    FOR    ${high}    IN    1040    768    700    640
        Resize Window    1440    ${high}
        Sleep    0.1s
        Item Property Should Be    ovcp-pad-how-1-50    text    crossfade
        Should Be Visible    ovcp-pad-how-1-50
        Should Not Overlap    ovcp-pad-how-1-50    ovcp-pad-name-1-50
        Should Not Overlap    ovcp-pad-how-1-50    ovcp-pad-icon-1-50
        ${pad}=    Get Property    ovcp-pad-1-10    height
        Log    ${high}: a shortcut is ${pad} high    console=True
        Take Screenshot    low-signs-${high}
        # where the chip goes: only the highest of these has room for it under the name (#1034)
        IF    ${high} == 768    Should Not Be Visible    ovcp-pad-then-1-10
    END
    Should Not Be Visible    ovcp-pad-then-1-10
    Resize Window    1440    1040
    Should Be Visible    ovcp-pad-then-1-10
    Should Not Overlap    ovcp-pad-then-1-10    ovcp-pad-name-1-10
    Should Not Overlap    ovcp-pad-icon-1-10    ovcp-pad-name-1-10
    [Teardown]    Run Keywords    Screenshot If Failed    AND    Nothing Plays Or Is Armed    AND    Few Shortcuts Again

While The Server Is Away The Screen Says So And Comes Back
    [Tags]    DC-21    DC-33
    Stop OVCP Server
    Should Be Visible    ovcp-offline    timeout=5s
    Text Should Contain    ovcp-offline    Offline — reconnecting
    Text Should Be    ovcp-conn    Offline
    Take Screenshot    offline
    Start OVCP Server
    Should Not Be Visible    ovcp-offline    timeout=15s
    Text Should Be    ovcp-conn    Connected

A Covered Shortcut Has Another Edge And No Word
    [Documentation]    #837: only the one that plays says so.
    [Tags]    DC-23
    OVCP Send    PLAY 1-20 pause/organ-loop
    Text Should Be    ovcp-pad-state-1-20    PLAYING
    OVCP Send    PLAY 1-60 goals/rock-the-rink
    Text Should Be    ovcp-pad-state-1-60    PLAYING
    Wait Until Keyword Succeeds    5s    0.1s    Item Property Should Be    ovcp-pad-1-20    covered    true
    Should Not Be Visible    ovcp-pad-state-1-20
    Take Screenshot    covered
    # it comes back
    OVCP Send    STOP 1-60 MIX 0
    Text Should Be    ovcp-pad-state-1-20    PLAYING    timeout=5s
    Item Property Should Be    ovcp-pad-1-20    covered    false
    OVCP Send    STOP 1-20 MIX 0
