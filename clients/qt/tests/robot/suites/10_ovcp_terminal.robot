*** Settings ***
Documentation     The client's OVCP connection and the hidden OVCP terminal, against a real ovdj-engine.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop With OVCP
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start OV DJ Desktop With OVCP
    Start OVCP Server
    Start Client    --ovcp-terminal
    Client Should Be Connected
    OVCP Should Be Connected

Terminal Shot
    [Arguments]    ${name}
    Take Screenshot    ${name}    item=term-input

*** Test Cases ***
The Client Says Hello And Subscribes
    [Tags]    DC-16
    ${name}=    OVCP Name
    Should Start With    ${name}    desktop-
    OVCP Log Should Contain    → HELLO 0.1 ${name}
    OVCP Log Should Contain    ← 201 HELLO OK
    OVCP Log Should Contain    → SUBSCRIBE
    OVCP Log Should Contain    ← 201 SUBSCRIBE OK
    OVCP Log Should Contain    ← 200 CLS OK
    OVCP Log Should Contain    ← 200 SESSION OK

The Flag Opens The Terminal And Nothing On The Screens Points To It
    [Tags]    DC-17
    Should Be Visible    term-input
    Text Should Contain    term-address    127.0.0.1:
    ${hint}=    Get Text    footer-server
    Should Not Contain    ${hint}    OVCP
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
    OVCP Send    PING
    OVCP Log Should Contain    → PING${SPACE}${SPACE}\[REQ
    OVCP Log Should Contain    ← 201 PING OK${SPACE}${SPACE}\[RES
    OVCP Log Should Contain    \n${SPACE * 4}PONG
    Text Should Be    term-input    ${EMPTY}
    OVCP Send    PLYA 1-60
    OVCP Log Should Contain    ← 400 ERROR
    Terminal Shot    ping

Up And Down Go Through The Lines Typed
    [Tags]    DC-19
    OVCP Send    VERSION
    OVCP Log Should Contain    OV DJ 0.1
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
    OVCP Send    LANE ADD 1-35 "Big save"
    OVCP Log Should Contain    ⇐ 101 LANE
    Type Into    term-input    PLAY Big
    Press Key    Tab    item=term-input
    Text Should Be    term-input    PLAY 1-35${SPACE}
    Type Into    term-input    ${EMPTY}

Tab Completes The Lane Model: LOADBG AT, CLEAR n, MOVE, AUTO And MIX, LANE MOVE, No QUEUE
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
    Type Into    term-input    LANE MOVE 1-6
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LANE MOVE 1-60${SPACE}
    Type Into    term-input    QU
    Press Key    Tab    item=term-input
    Text Should Be    term-input    QU
    OVCP Send    LOADBG 1-60 goals/away-horn
    OVCP Send    LOADBG 1-60 goals/rock-the-rink AT 1
    OVCP Log Should Contain    ⇐ 101 WAITING
    OVCP Send    CLEAR 1-60 2
    OVCP Log Should Contain    ← 202 CLEAR OK
    Type Into    term-input    MO
    Press Key    Tab    item=term-input
    Text Should Be    term-input    MOVE${SPACE}
    OVCP Send    LOADBG 1-60 goals/away-horn
    OVCP Send    MOVE 1-60 2 1
    OVCP Log Should Contain    ← 202 MOVE OK
    OVCP Send    LANE SET 1-20 AUTO ON MIX 1500
    OVCP Log Should Contain    ← 202 LANE OK
    OVCP Send    STOP 1
    OVCP Log Should Contain    ← 401 STOP ERROR
    Type Into    term-input    ${EMPTY}

Events Show And TIME Events Can Be Hidden
    [Tags]    DC-18
    OVCP Send    PLAY 1-60 goals/rock-the-rink
    OVCP Log Should Contain    ⇐ 101 PLAY
    OVCP Log Should Contain    ⇐ 101 TIME    timeout=5s
    Click    term-filter-notime
    OVCP Log Should Not Contain    101 TIME
    Click    term-pause
    Text Should Be    term-pause    Paused ⏸
    Terminal Shot    no-time
    Click    term-pause
    Click    term-filter-all
    OVCP Log Should Contain    ⇐ 101 TIME
    OVCP Send    STOP 1-60
    OVCP Log Should Contain    ← 202 STOP OK
    Click    term-clear
    OVCP Log Should Not Contain    STOP 1-60

An Idle Connection Stays Up With Keepalive PINGs
    [Tags]    DC-16
    [Documentation]    The server closes a connection that is silent for 15 s: the client PINGs every 5 s, and the terminal hides those PINGs unless asked.
    Click    term-clear
    Click    term-keepalive
    # 4 PINGs at 5 s are over 15 s of what would otherwise be silence, so the server's rule is tested too.
    OVCP Log Should Count    → PING    4    timeout=30s
    OVCP Log Should Contain    ← 201 PING OK
    OVCP Log Should Not Contain    HELLO
    OVCP Log Should Not Contain    lost the connection
    OVCP Should Be Connected
    Click    term-keepalive
    OVCP Log Should Not Contain    → PING

The Connection Comes Back With The Server
    [Tags]    DC-16
    Stop OVCP Server
    OVCP Log Should Contain    lost the connection    timeout=5s
    Text Should Contain    term-address    not connected
    Start OVCP Server
    OVCP Should Be Connected    timeout=10s
    OVCP Log Should Contain    ← 201 SUBSCRIBE OK    timeout=5s

Tab Completes A Streaming Track By Its Title Or Artist
    [Tags]    DC-36
    [Documentation]    No Spotify here: the server knows four invented tracks from its file of tracks learned, as after
    ...    a restart. The client asks for them (STREAMING TRACKS); the list shows "title – artist", the line gets the clip.
    Click    term-clear
    Stop OVCP Server
    Seed Streaming Tracks    streaming-tracks.json
    Start OVCP Server
    OVCP Should Be Connected    timeout=10s
    OVCP Log Should Contain    → STREAMING TRACKS    timeout=5s
    OVCP Log Should Contain    Zamboni Waltz    timeout=5s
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
    OVCP Log Should Contain    ← 202 LOADBG OK
    # files still complete by their names
    Type Into    term-input    LOADBG 1-60 goals/r
    Press Key    Tab    item=term-input
    Text Should Be    term-input    LOADBG 1-60 goals/rock-the-rink${SPACE}
    Type Into    term-input    ${EMPTY}
