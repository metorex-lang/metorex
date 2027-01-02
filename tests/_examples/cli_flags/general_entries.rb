# Calls METOREX_COUNTERS reports as entered without the plain entry, one
# group for each thing that keeps a call from it, and readers answered
# without a body run.
class Account
  attr_reader :balance

  def initialize(balance)
    @balance = balance
  end

  def deposit(amount, note = noted = nil) = @balance += amount

  def quote(amount, via = :teller) = amount

  def tag(**options) = options.size

  def label(options) = options.size

  def fee(rate:) = rate
end

module Audited
  def audited = :audited
end

module Stamped
  def stamp = :stamped
end

class Account
  include Audited
  include Stamped

  def self.open(balance) = new(balance)

  def stamp = super
end

class NilClass
  def missing_value = :none
end

class Ledger < Hash
  def total = 0
end

account = Account.new(10)
3.times { account.deposit(5) }
3.times { account.quote(5, :atm) }
3.times { account.balance }
3.times { account.label(currency: "USD") }
3.times { account.fee(**{ rate: 2 }) }
3.times { account.audited }
3.times { account.stamp }
3.times { Account.open(1) }
3.times { nil.missing_value }
ledger = Ledger.new
3.times { ledger.total }

singled = Account.new(1)
def singled.extra = :extra
3.times { singled.label({}) }

3.times do
  account.label
rescue ArgumentError
  nil
end

trace = TracePoint.new(:line) {}
trace.enable
account.label({})
trace.disable

module Cents
  refine Integer do
    def cents = self * 100
  end
end

using Cents
account.label({})
3.cents
puts account.balance
