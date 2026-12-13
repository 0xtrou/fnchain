# pragma version ^0.4.0
# Test contract for the Vyper path of evm.compile, evm.source.verify and
# evm.decompile. Written for Fnchain tests only.

count: public(uint256)
owner: public(address)

event Bumped:
    by: indexed(address)
    value: uint256

@deploy
def __init__():
    self.owner = msg.sender

@external
def bump(step: uint256):
    self.count += step
    log Bumped(msg.sender, self.count)
