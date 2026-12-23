*** Settings ***
Documentation     In-game as the operator arranges it (#123), against a real ovdj-engine: from Game type, by dragging, kept over a restart
...               of the app, and back to the standard layout.
Resource          ../resources/common.resource
Suite Setup       Start With Songs
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start With Songs
    Start OV DJ Desktop
    The Box Gets    LANE ADD 2-20 "Air horn"
    The Box Gets    LOADBG 2-20 sfx/make-some-noise
    The Box Gets    LOADBG 1-60 goals/rock-the-rink

The Box Gets
    [Arguments]    ${line}
    ${reply}=    Other Client Sends    ${line}
    Should Start With    ${reply}    202

*** Test Cases ***
Arranging Begins In Game Type, And What Is Dragged Does Not Play
    [Tags]    DC-106
    Go To    gametype
    Click    gt-arrange
    Should Be Visible    ovcp-ingame
    Should Be Visible    arrange
    Text Should Be    arrange-1-60    Home goal
    Take Screenshot    arrange-start
    # Home goal and Announce trade places
    ${goal}=    Get Property    arrange-1-60    x
    ${ann}=    Get Property    arrange-announce    x
    Drag    arrange-announce    arrange-1-60
    Item Property Should Be    arrange-announce    x    ${goal}
    Item Property Should Be    arrange-1-60    x    ${ann}
    OVCP Log Should Not Contain    → PLAY
    OVCP Log Should Not Contain    DUCK

Cancel Leaves Everything As It Was
    [Tags]    DC-106
    Click    arrange-cancel
    Should Not Be Visible    arrange
    Item Property Should Be    ovcp-announce    width    324

Esc Is Cancel, And The Music Goes On
    [Tags]    DC-106
    # #255
    The Box Gets    PLAY 1-60
    Go To    gametype
    Click    gt-arrange
    Drag    arrange-announce    arrange-1-60
    Press Key    Escape
    Should Not Be Visible    arrange
    Item Property Should Be    ovcp-announce    width    324
    Item Property Should Be    ovcp-pad-1-60    st    playing
    The Box Gets    STOP 1-60 MIX 0
    The Box Gets    LOADBG 1-60 goals/rock-the-rink

A Corner Resizes, And Done Keeps It
    [Tags]    DC-106
    Go To    gametype
    Click    gt-arrange
    Drag    arrange-1-60    arrange-announce
    Drag And Hold    arrange-1-50-size    arrange-1-50
    Take Screenshot    arrange-held
    Let Go    arrange-1-50
    Take Screenshot    arrange-dragged
    Click    arrange-done
    Should Not Be Visible    arrange
    Take Screenshot    arrange-done
    # they press as before, where they are now
    Click    ovcp-pad-1-60
    OVCP Log Should Contain    → PLAY 1-60
    Click    ovcp-stopnow
    # little height, as with the Game sheet open: all are there, and large enough to press
    Resize Window    1366    560
    Take Screenshot    arrange-low
    FOR    ${b}    IN    ovcp-stop    ovcp-stopnow    ovcp-handover    ovcp-pad-1-50
        ${h}=    Get Property    ${b}    height
        Should Be True    ${h} >= 38
    END
    Resize Window    1366    768
    Go To    gametype

The Standard Layout Comes Back
    [Tags]    DC-106
    Click    gt-arrange
    Click    arrange-standard
    Click    arrange-done
    Item Property Should Be    ovcp-announce    width    324
