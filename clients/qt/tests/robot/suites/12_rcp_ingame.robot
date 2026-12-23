*** Settings ***
Documentation     In-game on RCP (#14) against a real ovdj-engine (fake audio, demo clips): the pads,
...               Announce, Stop music, Stop now, the keys, and the screen while the server is away. What the client sent
...               is read from its RCP terminal.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop On RCP
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start OV DJ Desktop On RCP
    Start RCP Server
    Start Client    --rcp-terminal
    RCP Should Be Connected
    Resize Window    1366    768
    Should Be Visible    rcp-ingame
    Text Should Be    rcp-conn    Connected

*** Test Cases ***
In-game Is The RCP Screen
    [Tags]    DC-21    DC-22    DC-65
    Should Be Visible    rcp-pad-1-60
    # the lanes by their names; no layer numbers
    Text Should Be    rcp-pad-name-1-60    Home goal
    Text Should Be    rcp-pad-name-2-10    Crowd SFX
    ${name}=    Get Text    rcp-pad-name-1-50
    Should Not Contain    ${name}    1-
    Text Should Be    rcp-np-title    Nothing playing
    # the level meter beside the landscape: nothing measured here (fake audio)
    Should Be Visible    rcp-meter
    Text Should Be    rcp-meter    –
    # the other views are on RCP too (#23)
    Go To    planning
    Go To    in-game
    Should Be Visible    rcp-pad-1-60

A Tap Plays A Pad And A Tap While It Plays Stops It
    [Tags]    DC-24
    RCP Send    LOADBG 1-60 goals/rock-the-rink
    Text Should Be    rcp-pad-song-1-60    Rock The Rink
    Click    rcp-pad-1-60
    RCP Log Should Contain    → PLAY 1-60${SPACE}${SPACE}\[REQ
    # the pad says its state and no time: that is the header's (#163)
    Text Should Be    rcp-pad-state-1-60    PLAYING
    Text Should Be    rcp-np-title    Rock The Rink
    Text Should Contain    rcp-np-time    0:01 /
    Take Screenshot    playing
    RCP Send    PAUSE 1-60
    Text Should Be    rcp-pad-state-1-60    PAUSED
    Text Should Contain    rcp-np-time    /
    Take Screenshot    paused
    RCP Send    RESUME 1-60
    Text Should Be    rcp-pad-state-1-60    PLAYING
    Click    rcp-pad-1-60
    RCP Log Should Contain    → STOP 1-60 MIX 800
    Text Should Be    rcp-np-title    Nothing playing    timeout=5s

A Mix Is Shown As One And Its Covers Crossfade
    [Tags]    DC-58    RP-96
    RCP Send    LOADBG 1-60 goals/rock-the-rink LENGTH 3000 AT 1
    RCP Send    LOADBG 1-60 pause/organ-loop SEEK 10000 LENGTH 9000 AUTO MIX 1500 FADE 3000 AT 2
    Text Should Be    rcp-pad-song-1-60    Rock The Rink
    Click    rcp-pad-1-60
    Text Should Be    rcp-np-title    Rock The Rink
    # 3 s and 9 s, over 1.5 s
    Text Should Contain    rcp-np-time    / 0:11
    Text Should Be    rcp-np-title    Organ Loop    timeout=5s
    Text Should Contain    rcp-np-time    / 0:11
    Item Property Should Be    rcp-np-cover    fading    true
    Take Screenshot    mix
    Item Property Should Be    rcp-np-cover    fading    false
    Click    rcp-pad-1-60
    Text Should Be    rcp-np-title    Nothing playing    timeout=5s

A Sound Effect Is A Shortcut Of The Second Group And Plays With The Music
    [Tags]    DC-25
    RCP Send    LANE ADD 2-20 "Goal horn" LOOP ON COLOR #f0c94a ICON horn
    RCP Send    LOADBG 2-20 sfx/make-some-noise
    RCP Send    LOADBG 1-60 goals/rock-the-rink
    Text Should Be    rcp-pad-name-2-20    Goal horn
    Click    rcp-pad-1-60
    Text Should Be    rcp-pad-state-1-60    PLAYING
    Click    rcp-pad-2-20
    RCP Log Should Contain    → PLAY 2-20
    RCP Log Should Not Contain    ALONGSIDE
    Text Should Be    rcp-pad-state-2-20    PLAYING
    Text Should Be    rcp-pad-state-1-60    PLAYING
    Take Screenshot    ingame-effects
    Click    rcp-stopnow
    # its sound is there again for the next press
    Item Property Should Be    rcp-pad-2-20    st    cued
    RCP Send    LANE REMOVE 2-20

The Level Of Announcements Is Set In Setup
    [Tags]    DC-24
    Go To Setup    sound
    Text Should Be    announce-level-text    20 %
    Press Key    Right    item=announce-level
    Text Should Be    announce-level-text    25 %
    Take Screenshot    settings-announce
    Go To    in-game
    Text Should Be    rcp-announce-sub    Lowers music to 25%
    Go To Setup    sound
    Press Key    Left    item=announce-level
    Text Should Be    announce-level-text    20 %
    Go To    in-game

Announce Ducks Every Channel And Brings It Back
    [Tags]    DC-24
    Click    rcp-announce
    RCP Log Should Contain    → MIXER 1 DUCK 0.20 300
    RCP Log Should Contain    → MIXER 2 DUCK 0.20 300
    Text Should Be    rcp-announce    Announcing
    Take Screenshot    announcing
    Click    rcp-announce
    RCP Log Should Contain    → MIXER 1 DUCK 1.0 800
    Text Should Be    rcp-announce    Announce    timeout=5s

Stop Music Fades Every Lane And Stop Now Cuts
    [Tags]    DC-24
    RCP Send    PLAY 1-60 goals/rock-the-rink
    # not by its shortcut: that says PLAYING until the song before has faded out (#266)
    Text Should Be    rcp-np-title    Rock The Rink
    Click    rcp-stop
    RCP Log Should Contain    → STOP 1-60 MIX 800
    Text Should Be    rcp-np-title    Nothing playing    timeout=5s
    RCP Send    PLAY 1-60 goals/rock-the-rink
    Text Should Be    rcp-np-title    Rock The Rink
    Click    rcp-stopnow
    RCP Log Should Contain    → STOP 1-60 MIX 0
    Text Should Be    rcp-np-title    Nothing playing    timeout=5s

F1 To F8 Play The Pads And Esc Stops The Music
    [Tags]    DC-24
    RCP Send    LOADBG 1-30 goals/away-horn
    Text Should Be    rcp-pad-song-1-30    Away Horn
    # the pads in order: Home goal, Away goal, Penalty, Power play…
    Press Key    F4    item=rcp-ingame
    RCP Log Should Contain    → PLAY 1-30${SPACE}${SPACE}\[REQ
    Text Should Contain    rcp-pad-state-1-30    PLAYING
    Press Key    Escape    item=rcp-ingame
    RCP Log Should Contain    → STOP 1-30 MIX 800

Esc Closes The Score Editor And Leaves The Music Alone
    [Tags]    DC-24
    # #216: what is open over the screen goes first, and only the next Esc is for the music
    RCP Send    PLAY 1-60 goals/rock-the-rink
    Text Should Contain    rcp-pad-state-1-60    PLAYING
    Click    rcp-score
    Should Be Visible    rcp-score-editor
    Press Key    Escape    item=rcp-ingame
    Should Not Be Visible    rcp-score-editor
    Text Should Contain    rcp-pad-state-1-60    PLAYING
    # the same when the key is the window's
    Click    rcp-score
    Should Be Visible    rcp-score-editor
    Press Key    Escape
    Should Not Be Visible    rcp-score-editor
    Text Should Contain    rcp-pad-state-1-60    PLAYING
    Press Key    Escape    item=rcp-ingame
    RCP Log Should Contain    → STOP 1-60 MIX 800
    Text Should Be    rcp-np-title    Nothing playing    timeout=5s

Space Does What A Press Of The Playing Shortcut Does
    [Tags]    DC-69
    RCP Send    LANE SET 1-60 HOLD OFF
    RCP Send    LOADBG 1-60 goals/rock-the-rink
    RCP Send    LOADBG 1-60 pause/organ-loop
    Click    rcp-pad-1-60
    Text Should Be    rcp-np-title    Rock The Rink
    # Stop goes to the next song: Space stops, and the next Space plays the next song
    Press Key    Space    item=rcp-ingame
    RCP Log Should Contain    → STOP 1-60 MIX 800
    Text Should Be    rcp-np-title    Nothing playing    timeout=5s
    # that one alone says CUED (#238)
    RCP Send    LOADBG 1-50 goals/away-horn
    Text Should Be    rcp-pad-song-1-50    Away Horn
    Text Should Be    rcp-pad-state-1-60    CUED
    Should Not Be Visible    rcp-pad-state-1-50
    Take Screenshot    cued
    Press Key    Space    item=rcp-ingame
    Text Should Be    rcp-np-title    Organ Loop    timeout=5s
    RCP Send    CLEAR 1-50
    # carries on where it stopped, set while it plays: Space pauses, and the next Space goes on with the same song
    RCP Send    LANE SET 1-60 HOLD ON
    Press Key    Space    item=rcp-ingame
    Text Should Contain    rcp-np-lane    Paused    timeout=5s
    Press Key    Space    item=rcp-ingame
    Text Should Be    rcp-np-title    Organ Loop
    Text Should Not Contain    rcp-np-lane    Paused    timeout=5s
    # and turned off again while it plays: Space stops it
    RCP Send    LANE SET 1-60 HOLD OFF
    Press Key    Space    item=rcp-ingame
    Text Should Be    rcp-np-title    Nothing playing    timeout=5s
    RCP Send    LANE SET 1-60 HOLD OFF
    RCP Send    CLEAR 1-60

What The Server Warns Of Stays Until It Is Pressed
    [Tags]    DC-102
    # #218: a shortcut starts another one that has no song
    RCP Send    LOADBG 1-60 goals/rock-the-rink
    RCP Send    LANE SET 1-60 WITH 2-10
    Should Not Be Visible    rcp-warning
    RCP Send    PLAY 1-60
    Text Should Contain    rcp-warning    did not start with Home goal: it has no song to play
    Take Screenshot    warning
    # on every view, and it covers nothing there
    Go To    planning
    Should Be Visible    rcp-warning
    Take Screenshot    warning-set-list
    Click    rcp-warning
    Should Not Be Visible    rcp-warning
    Go To    in-game
    Should Not Be Visible    rcp-warning
    # a screen that comes later is told too
    Stop Client
    Start Client    --rcp-terminal
    RCP Should Be Connected
    Resize Window    1366    768
    Text Should Contain    rcp-warning    it has no song to play    timeout=5s
    Click    rcp-warning
    RCP Send    STOP 1-60 MIX 0
    RCP Send    LANE SET 1-60 WITH OFF
    RCP Send    CLEAR 1-60

A Notice Stands In The Middle, The Same On Every View
    [Tags]    DC-103
    # #235
    RCP Send    CLEAR 1-50
    Click    rcp-pad-1-50
    Text Should Contain    rcp-toast    nothing cued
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
        ${cut}=    Get Property    rcp-pad-name-${lane}    truncated
        Should Not Be True    ${cut}    the name of ${lane} is cut
    END
    Take Screenshot    pad-text-large
    Go To Setup    look
    Click    padtext-medium
    Go To    in-game

While The Server Is Away The Screen Says So And Comes Back
    [Tags]    DC-21    DC-33
    Stop RCP Server
    Should Be Visible    rcp-offline    timeout=5s
    Text Should Contain    rcp-offline    Offline — reconnecting
    Text Should Be    rcp-conn    Offline
    Take Screenshot    offline
    Start RCP Server
    Should Not Be Visible    rcp-offline    timeout=15s
    Text Should Be    rcp-conn    Connected
