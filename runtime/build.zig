const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    const rt_mod = b.createModule(.{
        .root_source_file = b.path("src/root.zig"),
        .target = target,
        .optimize = optimize,
        .single_threaded = true,
    });

    const lib = b.addLibrary(.{
        .linkage = .static,
        .name = "gaggle",
        .root_module = rt_mod,
    });

    lib.bundle_compiler_rt = true;

    const init = b.addObject(.{
        .name = "init",
        .root_module = b.createModule(.{
            .root_source_file = b.path("src/init.zig"),
            .target = target,
            .optimize = optimize,
            .single_threaded = true,
        }),
    });

    const filename = "init.o"; // TODO: make this support windows too

    const install_init = b.addInstallFile(init.getEmittedBin(), filename);

    b.installArtifact(lib);
    b.getInstallStep().dependOn(&install_init.step);

    const tests = b.addTest(.{
        .root_module = rt_mod,
    });
    const run_tests = b.addRunArtifact(tests);

    const test_step = b.step("test", "Run runtime tests");
    test_step.dependOn(&run_tests.step);
}
