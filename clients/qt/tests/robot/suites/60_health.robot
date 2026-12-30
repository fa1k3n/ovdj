*** Settings ***
Documentation     How OV DJ Engine is (#737): Setup › OV DJ Engine › Health, on a computer that says it is a Raspberry Pi.
Resource          ../resources/common.resource
Suite Setup       Start On A Pi
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Keywords ***
Start On A Pi
    The Computer Is A Pi    temp=55000
    Start OV DJ Desktop
    Go To Setup    server

*** Test Cases ***
Everything Is Fine
    [Tags]    DC-187    RP-228
    Should Be Visible    server-url
    Should Not Be Visible    health-title
    Click    engine-health
    Should Not Be Visible    server-url
    Text Should Be    health-title    Everything is fine    15s
    Text Should Contain    health-text    55 °C, no dropouts in the last hour
    Text Should Be    health-temp-value    55
    Text Should Be    health-power-value    Good
    Text Should Be    health-output-0-name    default
    # what this computer cannot say is not there, and no game is followed
    Should Not Be Visible    health-site
    Should Not Be Visible    health-wifi
    Take Screenshot    health

It Gets Hot, And The Power Is Weak
    [Tags]    DC-187    RP-228
    The Computer Is A Pi    temp=72400    weak=1
    Text Should Be    health-title    Hot: 72 °C · The power is too weak    25s
    Text Should Contain    health-text    more air
    Text Should Be    health-power-value    Too weak
    Take Screenshot    health-hot

This Game, And Back
    [Tags]    DC-187
    Click    health-for-game
    Text Should Be    health-temp-value    72
    Take Screenshot    health-game
    Click    health-for-hour
    Click    engine-connection
    Should Be Visible    server-url
    Should Not Be Visible    health-title
