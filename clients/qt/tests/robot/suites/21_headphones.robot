*** Settings ***
Documentation     The operator's headphones (#90): a server with a PFL bus (#215). What is listened to goes there, and no command
...               goes to a lane of the arena.
Resource          ../resources/common.resource
Suite Setup       Start With Headphones
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Headphones
    Give The Venue Headphones
    Start OV DJ Desktop
    OVCP Send    LOADBG 1-60 goals/rock-the-rink SEEK 5000
    OVCP Send    LOADBG 1-40 goals/rock-the-rink
    OVCP Send    LOADBG 1-40 pause/organ-loop AUTO MIX 2000

The Headphones Play
    [Arguments]    ${song}
    Text Should Contain    headphones-now    ${song}

The Headphones Are Silent
    Should Not Be Visible    headphones-now

*** Test Cases ***
A Shortcut Is Heard Before The Arena Hears It
    [Tags]    DC-86
    The Headphones Are Silent
    Should Not Be Visible    listening-tint
    Text Should Be    ovcp-pad-song-1-60    Rock The Rink
    Click    headphones-listen
    Should Be Visible    listening-tint
    Text Should Be    headphones-listen    Listening
    Click    ovcp-pad-1-60
    OVCP Log Should Contain    → LOADBG PFL goals/rock-the-rink SEEK 5000
    The Headphones Play    Rock The Rink
    # the shortcut itself waits as before
    Text Should Be    ovcp-pad-song-1-60    Rock The Rink
    Should Be Visible    ovcp-pad-heard-1-60
    Take Screenshot    headphones-ingame
    Click    ovcp-pad-1-60
    The Headphones Are Silent
    Click    headphones-listen
    Should Not Be Visible    listening-tint
    # and it plays for the arena beside what is listened to
    Click    ovcp-pad-1-60
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    Click    headphones-listen
    Click    ovcp-pad-1-40
    The Headphones Play    Rock The Rink
    Click    headphones-listen
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    # silence from any view
    Click    headphones-now
    The Headphones Are Silent
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    OVCP Send    STOP 1-60 MIX 0

A Lane That Plays On By Itself Does So In The Headphones
    [Tags]    DC-86
    # #227: the song's end is not the end of the listening
    OVCP Send    CLEAR 1-60
    OVCP Send    LOADBG 1-60 goals/rock-the-rink LENGTH 1500
    OVCP Send    LOADBG 1-60 pause/organ-loop
    OVCP Send    LANE SET 1-60 AUTO ON MIX 300
    OVCP Log Should Contain    101 LANE
    Sleep    0.3s    # the screen has the lane as it is now
    Click    headphones-listen
    Click    ovcp-pad-1-60
    The Headphones Play    Rock The Rink
    Sleep    2s
    The Headphones Play    Organ Loop
    Should Be Visible    ovcp-pad-heard-1-60
    # the arena heard nothing, and the lane is as it was
    Item Property Should Be    ovcp-pad-1-60    st    cued
    Click    headphones-now
    The Headphones Are Silent
    Click    headphones-listen
    OVCP Send    LANE SET 1-60 AUTO OFF MIX 0
    OVCP Send    CLEAR 1-60
    OVCP Send    LOADBG 1-60 goals/rock-the-rink SEEK 5000

Media Is Heard In The Headphones
    [Tags]    DC-86
    Go To    tracks
    Type Into    media-search    organ
    Click    media-song-0
    Click    media-play
    OVCP Log Should Contain    → PLAY PFL pause/organ-loop SEEK 0
    The Headphones Play    Organ Loop
    Text Should Be    media-play    Pause
    Click    media-play
    The Headphones Are Silent
    Click    media-song-0-ear
    The Headphones Play    Organ Loop
    Click    media-song-0-ear
    The Headphones Are Silent
    # with the headphones button on, a press of a song is enough
    Click    headphones-listen
    Click    media-song-0
    The Headphones Play    Organ Loop
    Click    headphones-now
    Click    headphones-listen

Two Songs Are Chosen Between
    [Tags]    DC-87
    Click    media-ab
    Text Should Be    ab-a    Set from the line
    Click    ab-a
    Text Should Contain    ab-a    Organ Loop
    Type Into    media-search    rock the rink
    Click    media-song-0
    Press Key    Right    Shift    item=view-tracks
    Press Key    Right    Shift    item=view-tracks
    Click    ab-b
    Text Should Contain    ab-b    0:02.0
    Click    ab-switch
    The Headphones Play    Organ Loop
    Press Key    X    item=view-tracks
    The Headphones Play    Rock The Rink
    Take Screenshot    headphones-ab
    Text Should Be    ab-keep    Keep B
    Click    ab-keep
    OVCP Log Should Contain    → POINTS goals/rock-the-rink IN 2000
    The Headphones Are Silent
    Click    media-ab
    Should Not Be Visible    ab-a

The Set List And A Transition
    [Tags]    DC-86    DC-88
    Go To    planning
    Click    plan-view-timeline
    Click    tl-1-40-0-bar    at=0.2
    Click    tl-whole
    # Play is for the arena, as without headphones …
    Click    tl-play
    OVCP Log Should Contain    → PLAY 1-40 PREVIEW PLAN
    The Headphones Are Silent
    Text Should Be    tl-play    Pause
    # over to the headphones while it is heard there: the arena's ends
    Click    headphones-listen
    Click    tl-first
    OVCP Log Should Contain    → STOP 1-40
    The Headphones Play    Rock The Rink
    Text Should Be    tl-play    Pause
    Click    tl-play
    The Headphones Are Silent
    Text Should Be    tl-play    Play
    Click    headphones-listen
    # … and for the headphones while their button is on
    Click    headphones-listen
    Click    tl-play
    OVCP Log Should Contain    → LOADBG PFL pause/organ-loop
    The Headphones Play    Rock The Rink
    Text Should Be    tl-play    Pause
    Click    tl-play
    The Headphones Are Silent
    Click    headphones-listen
    Click    tl-1-40-song-2-join
    Text Should Be    tl-play    Play
    Take Screenshot    headphones-timeline
    Click    tl-1-40-song-2-join-ear
    OVCP Log Should Contain    LENGTH 10000 AUTO MIX 2000
    The Headphones Play    Rock The Rink
    Click    headphones-now
    The Headphones Are Silent

A Lane Is In The Headphones Before Its Fader
    [Tags]    DC-96
    Text Should Be    tl-1-60-pfl    off
    Click    tl-1-60-pfl
    OVCP Log Should Contain    → MIXER 1-60 PFL ON
    Text Should Be    tl-1-60-pfl    on
    ${says}=    Get Property    tl-1-60-pfl    says
    Should Be Equal    ${says}    PFL is on: this lane is in the headphones
    Take Screenshot    pfl-timeline
    Click    plan-view-covers
    Text Should Be    plan-1-60-pfl    on
    Take Screenshot    pfl-covers
    Click    plan-1-60-pfl
    OVCP Log Should Contain    → MIXER 1-60 PFL OFF
    Text Should Be    plan-1-60-pfl    off

The Arena Is Mixed In
    [Tags]    DC-89
    Go To    in-game
    Click    headphones-mix
    Text Should Be    headphones-blend-says    Only what you listen to
    Click    headphones-blend    at=0.5
    OVCP Log Should Contain    → MIXER PFL BLEND 0.5
    Text Should Contain    headphones-blend-says    of what the arena hears
    Click    headphones-level-less
    OVCP Log Should Contain    → MIXER PFL MASTERVOLUME 0.94
    Take Screenshot    headphones-mix
    # Esc closes the sliders, and the arena's music goes on (#215)
    OVCP Send    PLAY 1-60 goals/rock-the-rink
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    Press Key    Escape
    Should Not Be Visible    headphones-blend-says
    Sleep    0.3s
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    OVCP Send    STOP 1-60 MIX 0

The Headphones Key On The Stream Deck
    [Tags]    SD-27
    Go To Setup    sound
    Text Should Be    headphones-status    Ready
    Take Screenshot    headphones-setup
    Go To Setup    deck
    Click    toggle-deck
    Stream Deck Should Be    deck    true
    Click    deck-edit-7
    Click    deck-fn-headphones
    Deck Key Should Be    7    sub    Hold to listen
    Press Deck Key    7    hold=0.2s
    The Headphones Are Silent
    Click    toggle-deck

Nothing Of It Went To The Arena
    [Tags]    DC-86
    OVCP Log Should Not Contain    → PLAY 1-40 pause
    OVCP Log Should Not Contain    → MIXER 1-40
