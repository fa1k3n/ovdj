*** Settings ***
Documentation     The Engine password in the guide of a box's first start (#763), under the Wi-Fi's: it is set before the network is changed.
Resource          ../resources/common.resource
Library           ../KitStandIn.py
Suite Setup       Start With A Box That Is New
Suite Teardown    Run Keywords    Stop OV DJ Desktop    AND    Remove The Kit
Test Teardown     Screenshot If Failed

*** Test Cases ***
The Password Is Chosen In The Guide
    [Tags]    DC-195    DC-185
    Should Be Visible    network-guide    10s
    Type Into    guide-name    Norrvik Music
    Type Into    guide-password    goal-horn-27
    Type Into    guide-engine-password    short
    Click    guide-save
    Text Should Contain    guide-wrong    at least 8 characters
    Should Not Be Visible    guide-join
    Type Into    guide-engine-password    rink-kiosk-88
    Should Not Be Visible    guide-wrong
    Take Screenshot    guide-engine-password
    Click    guide-save
    Text Should Be    guide-join    Now join the new Wi-Fi    15s
    The Kit Should Have    own    Norrvik Music    goal-horn-27    SE
    Wait Until Keyword Succeeds    5s    0.3s    Another Device Pairs
    # the phone is no Admin, so it is told nothing of the password (#846)
    ${reply}=    Other Client Sends    PASSWORD
    Should Start With    ${reply}    403
    OVCP Log Should Contain    "set":true
    OVCP Log Should Not Contain    rink-kiosk-88

*** Keywords ***
Start With A Box That Is New
    # new only when this computer has paired: the guide would be in the way
    Make A Kit    1.0
    Start OV DJ Desktop
    Restart OVCP Server As A Box
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    Should Be Visible    pair-dialog
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Should Not Be Visible    pair-dialog
    The Kit Is New Again

Another Device Pairs
    ${pin}=    The Servers PIN
    ${reply}=    Other Client Sends    PAIR ${pin} Phone
    Should Start With    ${reply}    201
