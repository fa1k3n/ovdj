*** Settings ***
Documentation     A lane whose songs go over into each other on the beat (#529), against a real ovdj-engine that has measured their
...               beats: chosen in the lane's dialog, and said at each join in the Set list.
Resource          ../resources/common.resource
Suite Setup       Start With Three Tempos
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Three Tempos
    ${folder}=    Make Music Folder
    Add A Song With A Beat    ${folder}    steady    120
    Add A Song With A Beat    ${folder}    near    122
    Add A Song With A Beat    ${folder}    far    150
    Give The Venue Its Music On Desks
    Start OVCP Server    --sound    --media    ${folder}
    Start Client    --ovcp-terminal
    OVCP Should Be Connected
    FOR    ${song}    IN    steady    near    far
        Wait Until Keyword Succeeds    30s    0.5s    The Beats Are Measured    ${song}
        OVCP Send    LOADBG 1-20 test/${song}
    END

The Beats Are Measured
    [Arguments]    ${song}
    ${reply}=    Other Client Reads    MEDIA BEATS test/${song}
    Should Match Regexp    ${reply}    "beats":\\[\\d+,\\d+

Edit Break Music
    Right Click    plan-1-20-head
    Click    lane-menu-edit

The Dialog Says
    [Arguments]    ${text}
    Edit Break Music
    ${now}=    Get Text    lane-beat-says
    Click    lane-cancel
    Should Contain    ${now}    ${text}

*** Test Cases ***
On The Beat Is Chosen Beside The Crossfades
    [Tags]    DC-175    RP-206
    Go To    planning
    Should Not Be Visible    plan-1-20-1-meets
    Edit Break Music
    Should Not Be Visible    lane-beats-8
    Click    lane-mix-4000
    Click    lane-mix-beat
    Item Property Should Be    lane-mix-beat    kind    acc
    Item Property Should Be    lane-mix-4000    kind    ${EMPTY}
    Item Property Should Be    lane-beats-8    kind    acc
    # the crossfade chosen before is for the songs that do not fit
    Text Should Contain    lane-beat-says    crossfade over 4 s
    Take Screenshot    beat-lane-dialog
    Click    lane-save
    OVCP Log Should Contain    → LANE SET 1-20 MIX BEAT 8 MIX 4000 SMOOTH
    OVCP Send    LANE SET 1-20 AUTO ON
    Wait Until Keyword Succeeds    5s    0.2s    The Dialog Says    The songs that are next: on the beat.

Each Join Says How It Will Be
    [Tags]    DC-175    RP-206
    Go To    planning
    Text Should Be    plan-1-20-1-meets    On the beat
    Item Property Should Be    plan-1-20-1-meets    kind    beat
    Text Should Be    plan-1-20-2-meets    A crossfade: tempos too far apart
    Item Property Should Be    plan-1-20-2-meets    kind    fade
    # nothing comes before the first
    Should Not Be Visible    plan-1-20-0-meets
    Take Screenshot    beat-lane-setlist
    # and in the timeline
    Click    plan-view-timeline
    Text Should Be    tl-1-20-gap-0-meets    On the beat
    Text Should Be    tl-1-20-gap-1-meets    A crossfade: tempos too far apart
    Take Screenshot    beat-lane-timeline
    Click    plan-view-covers

They Meet On The Beat And A Plain Crossfade Is As Before
    [Tags]    DC-175    RP-206
    Go To    planning
    OVCP Send    PLAY 1-20
    OVCP Send    CALL 1-20 SEEK 28000
    # it is told a moment before it comes in where the songs meet; a crossfade begins at once
    OVCP Log Should Contain    "in":    timeout=20s
    Text Should Be    plan-1-20-2-meets    A crossfade: tempos too far apart
    OVCP Send    STOP 1-20 MIX 0
    Edit Break Music
    Click    lane-mix-2000
    Should Not Be Visible    lane-beat-says
    Click    lane-save
    OVCP Log Should Contain    → LANE SET 1-20 MIX 2000 SMOOTH
    Should Not Be Visible    plan-1-20-2-meets
