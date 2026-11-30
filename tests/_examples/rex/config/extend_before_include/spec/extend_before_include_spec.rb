# A module the configuration extends groups with is there by the time a
# shared context the configuration includes runs its body.
module Shelving
  def shelf_size = 17
end

RSpec.configure do |config|
  config.extend Shelving
end

RSpec.shared_context "a measured shelf" do
  let(:measured) { SHELF_SIZE }
  SHELF_SIZE = shelf_size
end

RSpec.configure do |config|
  config.include_context "a measured shelf"
end

RSpec.describe "a shelf" do
  it("is measured with the extended module") { expect(measured).to eq(17) }
end
