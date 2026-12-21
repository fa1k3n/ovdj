*** Settings ***
Documentation     In-game on RCP (#14) with a game from OVR: the score bar, the Game sheet (events, line-ups, read marks, the
...               3 s undo, sizes), the banners, and taps while the server streams events. Against the web screen's fake
...               RCP server (clients/rcp-web/dev/fake.mjs --tcp), whose game and players are invented.
Resource          ../resources/common.resource
Suite Setup       Start RinkDJ On The Fake
Suite Teardown    Stop RinkDJ
Test Teardown     Screenshot If Failed

*** Keywords ***
Start RinkDJ On The Fake
    Start Engine
    Start Fake RCP
    Start Client
    Resize Window    1366    768
    Should Be Visible    rcp-ingame
    Text Should Be    rcp-conn    Connected
    Should Be Visible    rcp-sheet

Row Should Be Struck
    [Arguments]    ${name}    ${struck}=True    ${timeout}=3s
    Wait Until Keyword Succeeds    ${timeout}    0.1s    Property Should Be    ${name}    struck    ${struck}

Property Should Be
    [Arguments]    ${name}    ${prop}    ${expected}
    ${v}=    Get Property    ${name}    ${prop}
    Should Be Equal As Strings    ${v}    ${expected}

*** Test Cases ***
The Score Bar Shows The Game From OVR
    [Tags]    DC-23
    Text Should Be    rcp-score-homecode    NOR
    Text Should Be    rcp-score-awaycode    HAM
    Text Should Be    rcp-score-home    2
    Text Should Be    rcp-score-away    1
    Text Should Be    rcp-period    Period 2 · from OVR
    Text Should Be    rcp-clock    12:47
    Text Should Contain    rcp-sheet-live    Live
    Take Screenshot    in-game-1366x768

The Screen At Each Size
    [Tags]    DC-23    DC-27    DC-32
    Fake    /fake/play?lane=1-60&at=86000
    Text Should Contain    rcp-pad-state-1-60    PLAYING ·
    FOR    ${size}    IN    1366x768    1456x816    1920x1080
        ${w}    ${h}=    Evaluate    "${size}".split("x")
        Resize Window    ${w}    ${h}
        FOR    ${lane}    IN    1-60    1-50    1-40    1-30    1-20    1-10    2-10
            Property Should Be    rcp-pad-name-${lane}    truncated    False
        END
        Take Screenshot    ${size}
    END
    Resize Window    1366    768
    Click    rcp-pad-1-60
    Fake Should Have Received    STOP 1-60 MIX 800

A Click Strikes An Event Through And A 3 s Hold Undoes It
    [Tags]    DC-28    DC-29
    Text Should Contain    rcp-row-3152-penalty-HAM    Brandell
    Click    rcp-row-3152-penalty-HAM
    Fake Should Have Received    MATCH READ 3152-penalty-HAM
    Row Should Be Struck    rcp-row-3152-penalty-HAM
    # letting go early changes nothing
    Press And Hold    rcp-row-3152-penalty-HAM    1s
    Sleep    0.5s
    Row Should Be Struck    rcp-row-3152-penalty-HAM
    Press And Hold    rcp-row-3152-penalty-HAM    3.4s
    Fake Should Have Received    MATCH UNREAD 3152-penalty-HAM
    Row Should Be Struck    rcp-row-3152-penalty-HAM    False

A New Event Counts On The Events Tab While Another Tab Shows
    [Tags]    DC-28
    Click    rcp-tab-home
    Fake    /fake/timeout
    Text Should Be    rcp-badge    1
    Click    rcp-tab-events
    Should Not Be Visible    rcp-badge

The Line-ups In Read-out Order, Struck Through Here
    [Tags]    DC-28    DC-29
    Click    rcp-tab-home
    Text Should Contain    rcp-lu-home:#1    Hugo Ekström
    Click    rcp-lu-home:#1
    Row Should Be Struck    rcp-lu-home:#1
    Press And Hold    rcp-lu-home:#1    3.4s
    Row Should Be Struck    rcp-lu-home:#1    False
    Click    rcp-sheet-max
    Should Be Visible    rcp-lu-home:#16
    Take Screenshot    home-maximized
    Click    rcp-tab-officials
    Text Should Contain    rcp-lu-officials:r0    Anna Domarsson
    Click    rcp-sheet-open
    Click    rcp-tab-events

The Game Sheet Collapses, Opens And Maximizes
    [Tags]    DC-27
    Click    rcp-sheet-collapsed
    Should Not Be Visible    rcp-events
    Should Be Visible    rcp-tab-events
    Take Screenshot    collapsed
    Click    rcp-tab-events
    Should Be Visible    rcp-events
    Click    rcp-sheet-max
    Should Not Be Visible    rcp-pads
    Click    rcp-sheet-open
    Should Be Visible    rcp-pads

The Game Sheet Follows The Server's OVR Connection
    [Tags]    DC-35    DC-27
    # Another screen turns the connection off (MATCH OVR OFF): the Game sheet goes here too, and comes back with it.
    Fake    /fake/ovr?on=false
    Should Not Be Visible    rcp-sheet
    Take Screenshot    ovr-off
    Fake    /fake/ovr?on=true
    Should Be Visible    rcp-sheet
    Text Should Contain    rcp-sheet-live    Live

The Sound Output Lost Shows Loudly
    [Tags]    DC-33
    Fake    /fake/output?state=lost&error=The+USB+card+was+pulled
    Text Should Contain    rcp-sound-banner    Sound output lost — The USB card was pulled
    Text Should Be    rcp-soundstate    Lost
    Take Screenshot    sound-lost
    Fake    /fake/output?state=ok
    Should Not Be Visible    rcp-sound-banner

Taps Are Never Lost While The Server Streams Events
    [Tags]    DC-26
    ${before}=    Fake Commands    PLAY 1-40
    ${stops}=    Fake Commands    STOP 1-40
    ${n0}=    Evaluate    len($before) + len($stops)
    Fake    /fake/storm?ms=50&for=60000&keep=1-20
    FOR    ${i}    IN RANGE    200
        Click    rcp-pad-1-40
    END
    Wait Until Keyword Succeeds    10s    0.2s    Pad Commands Should Be    ${n0 + 200}
    # the 3 s undo still works during the storm
    Click    rcp-row-2830-timeout-NOR
    Press And Hold    rcp-row-2830-timeout-NOR    3.4s
    Fake Should Have Received    MATCH UNREAD 2830-timeout-NOR
    Fake    /fake/storm?for=0
    Click    rcp-stopnow

A Line-up Still Missing Before Puck Drop
    [Tags]    DC-28    DC-23
    Fake    /fake/roster?away=none
    Fake    /fake/pregame?mins=8
    # the line-up is read at connect and every 30 s: connect again
    Stop Client
    Start Client
    Resize Window    1366    768
    Text Should Be    rcp-period    Puck drop
    Click    rcp-tab-away
    Text Should Contain    rcp-lu-msg    Line-up still missing ·
    Take Screenshot    lineup-missing

*** Keywords ***
Pad Commands Should Be
    [Arguments]    ${n}
    ${p}=    Fake Commands    PLAY 1-40
    ${s}=    Fake Commands    STOP 1-40
    ${got}=    Evaluate    len($p) + len($s)
    Should Be Equal As Integers    ${got}    ${n}
