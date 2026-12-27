*** Settings ***
Documentation     A portable kit's update (#490) from the desk: a release at (a stand-in for) GitHub is fetched, sent to the real ovdj-engine
...               while a song plays, and installed by the kit's own programs when the song is over. What came of it is said.
Resource          ../resources/common.resource
Library           ../KitStandIn.py
Suite Setup       Start With A Kit
Suite Teardown    Run Keywords    Stop OV DJ Desktop    AND    Remove The Kit
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With A Kit
    Make A Kit    1.0
    Start OV DJ Desktop

The Kit Is Back With
    [Arguments]    ${version}
    Kit Starts Again With    ${version}
    Start OVCP Server
    OVCP Should Be Connected

*** Test Cases ***
Nothing New
    [Tags]    DC-175
    Go To Setup    server
    Text Should Be    engine-update-title    OV DJ 1.0
    Text Should Contain    engine-update-text    The newest version. Looked for today
    Should Not Be Visible    setup-wrong-server
    Should Not Be Visible    engine-update-note
    Take Screenshot    engine-none

A New Release Is Told Once, And Never On In-Game
    [Tags]    DC-175
    Publish A Release    1.1
    Click    engine-update-look
    Text Should Be    engine-update-title    OV DJ 1.1 is ready for OV DJ Engine
    Should Be Visible    setup-wrong-server
    Text Should Be    engine-update-note-text    OV DJ 1.1. It takes about 5 minutes, when nothing plays.
    Take Screenshot    engine-ready
    Go To    in-game
    Should Not Be Visible    engine-update-note
    Go To    mixer
    Should Not Be Visible    engine-update-note
    Go To    planning
    Should Be Visible    engine-update-note
    Click    engine-update-note-later
    Should Not Be Visible    engine-update-note
    Go To Setup    server
    Text Should Be    engine-update-title    OV DJ 1.1 is ready for OV DJ Engine

It Is Sent While The Song Plays, And Waits For Its End
    [Tags]    DC-176    RP-205
    Other Client Sends    LANE SET 1-20 LOOP ON
    ${reply}=    Other Client Sends    PLAY 1-20 goals/rock-the-rink
    Should Start With    ${reply}    202
    Go To Setup    server
    Click    engine-update-install
    Text Should Be    engine-update-title    Fetching OV DJ 1.1
    Take Screenshot    engine-fetching
    Text Should Be    engine-update-title    1.1 is on OV DJ Engine, and waits    20s
    Should Be Visible    engine-update-later    10s
    Take Screenshot    engine-waiting
    Sleep    2s
    Kit Should Not Have Restarted
    # not now: it stays there, and is not sent again
    Click    engine-update-later
    Text Should Be    engine-update-title    OV DJ 1.1 is ready for OV DJ Engine    10s
    Click    engine-update-install
    Text Should Be    engine-update-title    1.1 is on OV DJ Engine, and waits    10s
    Other Client Sends    CLEAR 1-20
    Kit Should Have Restarted
    Text Should Be    engine-update-title    OV DJ Engine is being updated    10s
    Stop OVCP Server
    Text Should Be    engine-update-title    OV DJ Engine is being updated
    Take Screenshot    engine-restarting
    The Kit Is Back With    1.1
    Text Should Be    engine-update-title    OV DJ Engine is updated to 1.1    15s
    Take Screenshot    engine-updated
    Click    engine-update-ok
    Text Should Be    engine-update-title    OV DJ 1.1

One That Does Not Work Is Taken Back, And Said
    [Tags]    DC-176
    Publish A Release    1.2
    Click    engine-update-look
    Text Should Be    engine-update-title    OV DJ 1.2 is ready for OV DJ Engine
    Click    engine-update-install
    Kit Should Have Restarted    2
    Stop OVCP Server
    The Kit Is Back With    1.1
    Text Should Be    engine-update-title    The update to 1.2 did not work    15s
    Text Should Be    engine-update-text    OV DJ Engine is back on 1.1, as before. Nothing is lost.
    Take Screenshot    engine-back
    Click    engine-update-ok
    Text Should Contain    engine-update-text    1.2 did not work here, so it is not offered again.

A File That Is Not From OV DJ Is Refused
    [Tags]    DC-176    RP-196
    Publish A Release    1.3    wrong
    Click    engine-update-look
    Text Should Be    engine-update-title    OV DJ 1.3 is ready for OV DJ Engine
    Click    engine-update-install
    Text Should Be    engine-update-title    That is not an update from OV DJ    20s
    Text Should Be    engine-update-text    The file was not taken. Nothing was changed.
    Kit Should Not Have Restarted    2
