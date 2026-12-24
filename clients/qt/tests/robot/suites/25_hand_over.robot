*** Settings ***
Documentation     One shortcut goes over to another, and one press starts several (#220), against a real ovdj-engine: set up in Game type
...               and in the deck's editor, pressed in In-game and on the Stream Deck.
Resource          ../resources/common.resource
Suite Setup       Start With Songs
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Songs
    Start OV DJ Desktop
    The Box Gets    LANE ADD 2-20 "Air horn"
    The Box Gets    LOADBG 1-60 goals/rock-the-rink
    The Box Gets    LOADBG 1-60 goals/rock-the-rink
    The Box Gets    LOADBG 1-20 pause/organ-loop
    The Box Gets    LOADBG 2-20 sfx/make-some-noise

The Box Gets
    [Arguments]    ${line}
    ${reply}=    Other Client Sends    ${line}
    Should Start With    ${reply}    202

The Dialog Says
    [Arguments]    ${text}
    Double Click    gt-pad-1-60
    ${now}=    Get Text    lane-says
    IF    $text not in $now    Click    lane-cancel
    Should Contain    ${now}    ${text}

*** Test Cases ***
Without A Hand-Over The Button Is Gray
    [Tags]    DC-97
    Text Should Be    ovcp-handover    Nothing plays
    Should Be Disabled    ovcp-handover
    Should Not Be Visible    ovcp-pad-then-1-60

A Shortcut Is Set Up To Go Over To Another And To Start A Sound Effect
    [Tags]    DC-98
    Go To    gametype
    Double Click    gt-pad-1-60
    Should Be Visible    lane-mix-0
    Click    lane-then-1-20
    Text Should Contain    lane-says    at the end of the song
    # that is what the end of its song does now
    Should Not Be Visible    lane-mix-0
    Click    lane-n-2000
    Click    lane-with-2-20
    # the one it goes over to is only made ready: it is not among those that start
    Should Not Be Visible    lane-with-1-20
    Should Be Visible    lane-with-1-50
    Item Property Should Be    lane-with-2-20    on    true
    Item Property Should Be    lane-n-2000    kind    acc
    Take Screenshot    hand-over-gametype
    Click    lane-save
    OVCP Log Should Contain    → LANE SET 1-60 THEN 1-20 MIX 2000 WITH 2-20
    Text Should Be    gt-pad-1-60-then    Break music
    # on the beat: once it is saved, what the songs that are next will do is said, here that no beats are known
    Double Click    gt-pad-1-60
    Click    lane-beat
    Click    lane-n-16
    Click    lane-save
    OVCP Log Should Contain    → LANE SET 1-60 THEN 1-20 BEAT 16
    # the dialog has what the server has said when it is opened
    Wait Until Keyword Succeeds    5s    0.2s    The Dialog Says    The songs that are next: a crossfade: no beats known
    Click    lane-fade
    Click    lane-save
    OVCP Log Should Contain    → LANE SET 1-60 THEN 1-20 MIX 4000

One Press Starts Both And Hand Over Goes Over
    [Tags]    DC-97    DC-98
    Go To    in-game
    Text Should Be    ovcp-pad-then-1-60    Break music
    Click    ovcp-pad-1-60
    Text Should Contain    ovcp-pad-state-1-60    PLAYING
    Text Should Be    ovcp-pad-state-1-20    NEXT
    OVCP Log Should Contain    101 PLAY
    Text Should Be    ovcp-handover    To Break music, a crossfade
    Take Screenshot    hand-over-ingame
    Click    ovcp-handover
    OVCP Log Should Contain    → PLAY 1-60 THEN
    Text Should Contain    ovcp-pad-state-1-20    PLAYING
    # both are heard while they cross over (#266)
    Text Should Be    ovcp-pad-state-1-60    PLAYING    timeout=1s
    Take Screenshot    hand-over-crossing
    Item Property Should Be    ovcp-pad-1-60    st    cued    timeout=6s
    Should Be Disabled    ovcp-handover
    The Box Gets    STOP 1-20 MIX 0
    The Box Gets    STOP 2-20 MIX 0

The Set List Shows Where A Lane Goes Over To
    [Tags]    DC-99
    Go To    planning
    Should Be Visible    plan-1-60-then
    Text Should Be    plan-1-60-then    Break music
    Should Not Be Visible    plan-1-50-then
    Take Screenshot    hand-over-setlist
    # AUTO does not make it play its own next song: the other one comes
    The Box Gets    LANE SET 1-60 AUTO ON
    Item Property Should Be    plan-1-60-auto    on    true
    Click    plan-view-timeline
    Text Should Be    tl-1-60-then    Break music
    Text Should Be    tl-1-60-gap-0    Waits for the next press
    The Box Gets    LANE SET 1-60 AUTO OFF
    Item Property Should Be    tl-1-60-auto    on    false
    Click    plan-view-covers

The Deck Has A Key For It And Its Editor Lists The Lanes
    [Tags]    SD-29    SD-30
    Go To Setup    deck
    Click    toggle-deck
    Stream Deck Should Be    ovcp    true    timeout=10s
    Deck Key Should Be    14    label    Hand over
    Deck Key Should Be    14    sub    Nothing plays
    Click    deck-edit-0
    Text Should Be    deck-starts-name    Home goal
    Click    deck-with-1-40
    OVCP Log Should Contain    → LANE SET 1-60 WITH 2-20 1-40
    Click    deck-with-1-40
    OVCP Log Should Contain    → LANE SET 1-60 WITH 2-20
    Take Screenshot    hand-over-deck
    The Box Gets    LOADBG 1-20 pause/organ-loop
    Press Deck Key    0
    Deck Key Should Be    14    sub    Fade · Break music
    Deck Pictures    hand-over-keys
    Press Deck Key    14
    Deck Key Should Be    4    lit    true
    Deck Key Should Be    14    sub    Not set
