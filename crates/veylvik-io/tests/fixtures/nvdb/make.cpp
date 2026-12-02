// Writes ramp.nvdb: a "density" grid 24 x 16 x 8 voxels from index (0,0,0), density 0.25 at the bottom row
// (j = 0) rising to 1 at the top (j = 15).
#include <nanovdb/tools/GridBuilder.h>
#include <nanovdb/tools/CreateNanoGrid.h>
#include <nanovdb/io/IO.h>
#include <vector>
int main(int argc, char** argv) {
    using namespace nanovdb;
    tools::build::Grid<float> density(0.0f, "density", GridClass::FogVolume);
    auto a = density.getAccessor();
    for (int i = 0; i < 24; i++) for (int j = 0; j < 16; j++) for (int k = 0; k < 8; k++)
        a.setValue(Coord(i, j, k), 0.25f + 0.75f * float(j) / 15.0f);
    std::vector<GridHandle<HostBuffer>> handles;
    handles.push_back(tools::createNanoGrid(density));
    io::writeGrids(argv[1], handles, io::Codec::NONE);
}
