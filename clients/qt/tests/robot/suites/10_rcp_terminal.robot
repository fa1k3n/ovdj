*** Settings ***
Documentation     The client's RCP connection and the hidden RCP terminal, against a real ovdj-engine.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop With RCP
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start OV DJ Desktop With RCP
    Start RCP Server
    Start Client    --rcp-terminal
    Client Should Be Connected
    RCP Should Be Connected

Terminal Shot
    [Arguments]    ${name}
    Take Screenshot    ${name}    item=term-input

*** Test Cases ***
The Client Says Hello And Subscribes
    [Tags]    DC-16
    ${name}=    RCP Name
    Should Start With    ${name}    desktop-
    RCP Log Should Contain    → HELLO 0.1 ${name}
    RCP Log Should Contain    ← 201 HELLO OK
    RCP Log Should Contain    → SUBSCRIBE
    RCP Log Should Contain    ← 201 SUBSCRIBE OK
    RCP Log Should Contain    ← 200 CLS OK
    RCP Log Should Contain    ← 200 SESSION OK

The Flag Opens The Terminal And Nothing On The Screens Points To It
    [Tags]    DC-17
    Should Be Visible    term-input
    Text Should Contain    term-address    127.0.0.1:
    ${hint}=    Get Text    footer-server
    Should Not Contain    ${hint}    RCP
    Terminal Shot    opened

Ctrl+Shift+T Hides And Shows The Terminal
    [Tags]    DC-17
    Press Key    T    ctrl+shift
    Should Not Be Visible    term-input
    ${names}=    Visible Names    term-
    Should Be Empty    ${names}
    Press Key    T    ctrl+shift
    Should Be Visible    term-input

PING Gets Its Reply
    [Tags]    DC-18    DC-19
    RCP Send    PING
    RCP Log Should Contain    → PING${SPACE}${SPACE}\[REQ
    RCP Log Should Contain    ← 201 PING OK${SPACE}${SPACE}\[RES
    RCP Log Should Contain    \n${SPACE * 4}PONG
    Text Should Be    term-input    ${EMPTY}
    RCP Send    PLYA 1-60
    RCP Log Should Contain    ← 400 ERROR
    Terminal Shot    ping

Up And Down Go Through The Lines Typed
    [Tags]    DC-19
    RCP Send    VERSION
    RCP Log Should Contain    OV DJ 0.1
    Press Key    Up    item=term-input
    Text Should Be    term-input    VERSION
    Press Key    Up    item=term-input
    Text Should Be    term-input    PLYA 1-60
    Press Key    Down    item=term-input
    Press Key    Down    item=term-input
    Text Should Be    term-input    ${EMPTY}

Tab Completes A Lane From The Server's State
    [Tags]    DC-20
    Type Into    term-input    PLAY 1-6
    Press Key    Tab    item=term-input
    Text Should Be    term-input    PLAY 1-60${SPACE}
    Type Into    term-input    PLAY Hom
    Press Key    Tab    item=term-input
    Text Should Be    term-input    PLAY 1-60${SPACE}
    Type Into    term-input    pl
    Press Key    Tab    item=term-input
    Text Should Be    term-input    PLAY${SPACE}
    Type Into    term-input    PLAY 1-
    Press Key    Tab    item=term-input
    Should Be Visible    term-completions
    Text Should Be    term-cand-5    1-60
    Terminal Shot    lanes
    Press Key    Escape    item=term-input
    Should Not Be Visible    term-completions
    Text Should Be    term-input    PLAY 1-
    Type Into    term-input    ${EMPTY}

Tab Lists Candidates And Fills Their Common Beginning
    [Tags]    DC-20
    Type Into    term-input    LOADBG 1-60 go
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LOADBG 1-60 goals/
    Should Be Visible    term-completions
    Text Should Be    term-cand-0    goals/away-horn
    Text Should Be    term-cand-1    goals/rock-the-rink
    Terminal Shot    completion
    Press Key    Down    item=term-input
    Press Key    Return    item=term-input
    Should Not Be Visible    term-completions
    Text Should Be    term-input    LOADBG 1-60 goals/rock-the-rink${SPACE}
    RCP Send    LANE ADD 1-35 "Big save"
    RCP Log Should Contain    ⇐ 101 LANE
    Type Into    term-input    PLAY Big
    Press Key    Tab    item=term-input
    Text Should Be    term-input    PLAY 1-35${SPACE}
    Type Into    term-input    ${EMPTY}

Tab Completes The Lane Model: LOADBG AT, CLEAR n, MOVE, AUTO And MIX, ALONGSIDE, No QUEUE
    [Tags]    DC-20
    Type Into    term-input    LOADBG 1-60 goals/away-horn A
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LOADBG 1-60 goals/away-horn AT${SPACE}
    Type Into    term-input    LOADBG 1-60 goals/away-horn R
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LOADBG 1-60 goals/away-horn REPLACE${SPACE}
    Type Into    term-input    LANE SET 1-20 AU
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LANE SET 1-20 AUTO${SPACE}
    Type Into    term-input    LANE SET 1-20 AUTO ON M
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LANE SET 1-20 AUTO ON MIX${SPACE}
    Type Into    term-input    STOP 1-6
    Press Key    Tab    item=term-input
    Text Should Be    term-input    STOP 1-60${SPACE}
    Type Into    term-input    PLAY 2-10 sfx/make-some-noise AL
    Press Key    Tab    item=term-input
    Text Should Be    term-input    PLAY 2-10 sfx/make-some-noise ALONGSIDE${SPACE}
    Type Into    term-input    QU
    Press Key    Tab    item=term-input
    Text Should Be    term-input    QU
    RCP Send    LOADBG 1-60 goals/away-horn
    RCP Send    LOADBG 1-60 goals/rock-the-rink AT 1
    RCP Log Should Contain    ⇐ 101 WAITING
    RCP Send    CLEAR 1-60 2
    RCP Log Should Contain    ← 202 CLEAR OK
    Type Into    term-input    MO
    Press Key    Tab    item=term-input
    Text Should Be    term-input    MOVE${SPACE}
    RCP Send    LOADBG 1-60 goals/away-horn
    RCP Send    MOVE 1-60 2 1
    RCP Log Should Contain    ← 202 MOVE OK
    RCP Send    LANE SET 1-20 AUTO ON MIX 1500
    RCP Log Should Contain    ← 202 LANE OK
    RCP Send    STOP 1
    RCP Log Should Contain    ← 401 STOP ERROR
    Type Into    term-input    ${EMPTY}

Events Show And TIME Events Can Be Hidden
    [Tags]    DC-18
    RCP Send    PLAY 1-60 goals/rock-the-rink
    RCP Log Should Contain    ⇐ 101 PLAY
    RCP Log Should Contain    ⇐ 101 TIME    timeout=5s
    Click    term-filter-notime
    RCP Log Should Not Contain    101 TIME
    Click    term-pause
    Text Should Be    term-pause    Paused ⏸
    Terminal Shot    no-time
    Click    term-pause
    Click    term-filter-all
    RCP Log Should Contain    ⇐ 101 TIME
    RCP Send    STOP 1-60
    RCP Log Should Contain    ← 202 STOP OK
    Click    term-clear
    RCP Log Should Not Contain    STOP 1-60

An Idle Connection Stays Up With Keepalive PINGs
    [Tags]    DC-16
    [Documentation]    The server closes a connection that is silent for 15 s: the client PINGs every 5 s, and the terminal hides those PINGs unless asked.
    Click    term-clear
    Click    term-keepalive
    # 4 PINGs at 5 s are over 15 s of what would otherwise be silence, so the server's rule is tested too.
    RCP Log Should Count    → PING    4    timeout=30s
    RCP Log Should Contain    ← 201 PING OK
    RCP Log Should Not Contain    HELLO
    RCP Log Should Not Contain    lost the connection
    RCP Should Be Connected
    Click    term-keepalive
    RCP Log Should Not Contain    → PING

The Connection Comes Back With The Server
    [Tags]    DC-16
    Stop RCP Server
    RCP Log Should Contain    lost the connection    timeout=5s
    Text Should Contain    term-address    not connected
    Start RCP Server
    RCP Should Be Connected    timeout=10s
    RCP Log Should Contain    ← 201 SUBSCRIBE OK    timeout=5s

Tab Completes A Streaming Track By Its Title Or Artist
    [Tags]    DC-36
    [Documentation]    No Spotify here: the server knows four invented tracks from its file of tracks learned, as after
    ...    a restart. The client asks for them (STREAMING TRACKS); the list shows "title – artist", the line gets the clip.
    Click    term-clear
    Stop RCP Server
    Seed Streaming Tracks    streaming-tracks.json
    Start RCP Server
    RCP Should Be Connected    timeout=10s
    RCP Log Should Contain    → STREAMING TRACKS    timeout=5s
    RCP Log Should Contain    Zamboni Waltz    timeout=5s
    Type Into    term-input    LOADBG 1-60 rock
    Press Key    Tab    item=term-input
    Should Be Visible    term-completions
    Text Should Be    term-cand-0    Rock And Roll Part Ice – Blue Line Band
    Text Should Be    term-cand-1    Rock The Rink – The Zambonis
    Text Should Be    term-input    LOADBG 1-60 rock
    Terminal Shot    tracks
    Press Key    Down    item=term-input
    Press Key    Return    item=term-input
    Should Not Be Visible    term-completions
    Text Should Be    term-input    LOADBG 1-60 spotify:track:0RinkDjFixtureTrack001${SPACE}
    # by the artist, one candidate: straight into the line; the server takes the clip
    Type Into    term-input    LOADBG 1-60 crew
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LOADBG 1-60 spotify:track:0RinkDjFixtureTrack004${SPACE}
    Press Key    Return    item=term-input
    RCP Log Should Contain    ← 202 LOADBG OK
    # files still complete by their names
    Type Into    term-input    LOADBG 1-60 goals/r
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LOADBG 1-60 goals/rock-the-rink${SPACE}
    Type Into    term-input    ${EMPTY}
