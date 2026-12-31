*** Settings ***
Documentation     Who a box has let in (#770, #768), and its password (#763): a device that came with a PIN is let in for 6 hours, or kept, or
...               forgotten, each under its cog; and a computer pairs with the password instead. The real engine, with the encrypted ports of a box.
Resource          ../resources/common.resource
Suite Setup       Start OV DJ Desktop
Suite Teardown    Stop OV DJ Desktop
Test Teardown     Screenshot If Failed

*** Test Cases ***
With A PIN This Computer Is Let In For Six Hours
    [Tags]    DC-193
    Restart OVCP Server As A Box
    ${there}=    OVCP Address
    Go To Setup    server
    Type Into    server-url    ${there}
    Click    btn-connect
    Should Be Visible    pair-dialog
    Text Should Contain    pair-lent    let in for 6 hours
    # there is no password yet
    Should Not Be Visible    pair-way
    Take Screenshot    pair-box
    Pair This Computer
    Text Should Contain    device-0    This computer | 6 h 0 min left | Paired by PIN

A Phone Is Kept And Forgotten Under Its Cog
    [Tags]    DC-193
    A Phone Pairs
    Text Should Contain    device-1    Phone | Connected | 6 h 0 min left
    Under The Cog    1    device-keep
    Text Should Contain    device-1    Phone | Connected | Kept
    # now that one is kept, this computer may not keep itself
    Under The Cog    0    device-keep
    Text Should Contain    toast    Only a device that is kept may do that
    ${reply}=    Other Client Sends    KEEP "${ME}" ON
    Should Start With    ${reply}    202
    Text Should Contain    device-0    This computer | Kept
    Click    device-1-cog
    Should Be Visible    device-forget
    Text Should Be    device-keep    Do not keep
    Take Screenshot    devices
    Press Key    Escape
    Should Not Be Visible    device-forget
    Under The Cog    1    device-forget
    Text Should Be    forget-title    Forget Phone?
    Take Screenshot    device-forget
    Click    forget-no
    Text Should Contain    device-1    Phone
    Under The Cog    1    device-forget
    Click    forget-yes
    Should Not Be Visible    device-1

The Password Is Chosen In Setup
    [Tags]    DC-194
    Text Should Contain    password-state    None.
    Click    password-change
    Type Into    password-new    short
    Click    password-save
    Text Should Contain    password-wrong    at least 8 characters
    Type Into    password-new    ${PASSWORD}
    Take Screenshot    password-new
    Click    password-save
    Text Should Contain    password-state    Set.    timeout=15s
    Should Not Be Visible    password-new
    OVCP Log Should Not Contain    ${PASSWORD}

A Computer Pairs With It And Is Kept
    [Tags]    DC-194
    Under The Cog    0    device-forget
    Click    forget-yes
    Should Be Visible    pair-dialog
    Click    pair-way
    Should Not Be Visible    pair-pin
    Keys Are In    pair-password
    Type Into    pair-password    wrong-one
    Click    pair-go
    Text Should Be    pair-error    Wrong password.    timeout=15s
    Take Screenshot    pair-password
    Click    pair-way
    Should Be Visible    pair-pin
    Click    pair-way
    Type Into    pair-password    ${PASSWORD}
    Click    pair-go
    Should Not Be Visible    pair-dialog    timeout=15s
    Text Should Contain    device-0    This computer | Kept | Paired by password
    OVCP Log Should Not Contain    ${PASSWORD}
    ${kept}=    What Is Kept Of The Pairing
    Should Not Contain    ${kept}    ${PASSWORD}

After Wrong Ones Only The Password Is Closed
    [Tags]    DC-194
    Under The Cog    0    device-forget
    Click    forget-yes
    Should Be Visible    pair-dialog
    Click    pair-way
    FOR    ${i}    IN RANGE    6
        Wait Until Keyword Succeeds    15s    0.1s    Text Should Be    pair-password    ${EMPTY}
        Type Into    pair-password    wrong-one-${i}
        Click    pair-go
        Text Should Contain    pair-error    ong password    timeout=15s
    END
    Text Should Contain    pair-error    Too many wrong passwords
    Take Screenshot    pair-password-closed
    Click    pair-way
    Pair This Computer

When The Time Is Over It Is Forgotten, But Not While It Is Here
    [Tags]    DC-193
    Under The Cog    0    device-forget
    Click    forget-yes
    Should Be Visible    pair-dialog
    Restart OVCP Server As A Box    lease=3,3
    Should Be Visible    pair-dialog    timeout=15s
    Pair This Computer
    A Phone Pairs
    Text Should Contain    device-1    Until it disconnects | Its 6 hours are over    timeout=10s
    # the phone says nothing, so its connection ends after 15 s
    Should Not Be Visible    device-1    timeout=40s
    Text Should Contain    device-0    This computer | Until it disconnects

*** Variables ***
${PASSWORD}    rink-kiosk-88

*** Keywords ***
Keys Are In
    [Arguments]    ${name}
    ${has}=    Has The Keys    ${name}
    Should Be True    ${has}

Pair This Computer
    ${pin}=    The Servers PIN
    Type Into    pair-pin    ${pin}
    Click    pair-go
    Should Not Be Visible    pair-dialog
    ${me}=    OVCP Name
    Set Suite Variable    ${ME}    ${me}

A Phone Pairs
    # a new PIN is printed a moment after a pairing
    Wait Until Keyword Succeeds    5s    0.3s    A Phone Sends The PIN

A Phone Sends The PIN
    ${pin}=    The Servers PIN
    ${reply}=    Other Client Sends    PAIR ${pin} Phone
    Should Start With    ${reply}    201

Under The Cog
    [Arguments]    ${device}    ${choice}
    Click    device-${device}-cog
    Click    ${choice}
