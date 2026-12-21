const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    const rt_mod = b.createModule(.{
        .root_source_file = b.path("src/root.zig"),
        .target = target,
        .optimize = optimize,
    });

    const lib = b.addLibrary(.{
        .linkage = .static,
        .name = "rt",
        .root_module = rt_mod,
    });

    b.installArtifact(lib);

    const tests = b.addTest(.{
        .root_module = rt_mod,
    });
    const run_tests = b.addRunArtifact(tests);

    const test_step = b.step("test", "Run runtime tests");
    test_step.dependOn(&run_tests.step);
}
