return {
	"stevearc/conform.nvim",
	opts = {
		formatters_by_ft = {
			toml = { "dprint" },
			json = { "dprint" },
			jsonc = { "dprint" },
			yaml = { "dprint" },
		},
		formatters = {
			dprint = {
				command = "cargo",
				prepend_args = { "bin", "dprint" },
			},
		},
	},
}
